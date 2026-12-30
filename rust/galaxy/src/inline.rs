//! Specialize suspending Galaxy helpers with explicit invocation frames.
//! The worklist, including argument evaluation and return scopes, is iterative.
mod exits;
pub mod expressions;
pub mod locals;

use crate::{
    calls::arguments,
    codecs,
    liveness::locals::indices,
    source::ScalarText,
    statements::{canonical, parse},
    Kind,
};
use expressions::stream;
use std::collections::{HashMap, HashSet};

pub type Names = HashSet<String>;
pub type Definition = (String, String, String);
pub type Helpers = HashMap<String, Definition>;
pub type Sites = Vec<(String, usize)>;
pub const LIMIT: usize = 128 * 1024;
pub fn expansion_limit() -> String {
    format!("expanded body exceeds {LIMIT} bytes")
}

pub(crate) fn generic(ty: &str) -> bool {
    codecs::TYPES.iter().any(|(t, _)| *t == ty)
}

#[derive(Default)]
struct Expansion {
    declarations: Vec<String>,
    output: Vec<String>,
    sites: Sites,
    bytes: usize,
    temps: usize,
}

pub(crate) fn parameter(spec: &str) -> Option<(&str, &str)> {
    let mut parts = spec.split_whitespace();
    let ty = parts.next()?;
    let var = parts.next()?;
    (parts.next().is_none() && ty.chars().all(crate::word) && var.chars().all(crate::word))
        .then_some((ty, var))
}

// Clock selection controls the scheduler at compile time. Fold a literal
// through a helper only if every reference to that parameter is exactly the
// second argument of Wait. Assignment, aliasing or shadowing defeats proof.
fn clock_parameter(body: &str, parameter: &str) -> Result<bool, String> {
    let syntax = crate::calls::Syntax::parse(body)?;
    let bindings = syntax
        .calls("Wait")
        .filter(|call| call.name == "Wait" && call.spans.len() == 2)
        .map(|call| call.spans[1])
        .collect::<HashSet<_>>();
    Ok(!bindings.is_empty()
        && syntax
            .items
            .iter()
            .filter(|t| t.text == parameter)
            .all(|t| bindings.contains(&(t.start, t.end))))
}

impl Expansion {
    fn charge(&mut self, line: &str) -> Result<(), String> {
        self.bytes += line.len() + 1;
        if self.bytes > LIMIT {
            return Err(expansion_limit());
        }
        Ok(())
    }
    fn emit(&mut self, line: String) -> Result<(), String> {
        self.charge(&line)?;
        self.output.push(line);
        Ok(())
    }
    fn temporary(&mut self, ty: &str) -> Result<String, String> {
        self.temps += 1;
        let temp = format!("uwEval{}", self.temps);
        let decl = format!("{ty} {temp};");
        self.charge(&decl)?;
        self.declarations.push(decl);
        Ok(temp)
    }
    fn declare(
        &mut self,
        aliases: &mut HashMap<String, String>,
        ty: &str,
        var: &str,
        shape: &str,
    ) -> Result<String, String> {
        if !generic(ty)
            && !matches!(
                ty,
                "playergroup"
                    | "trigger"
                    | "timer"
                    | "sound"
                    | "actor"
                    | "region"
                    | "bank"
                    | "wave"
                    | "transmission"
                    | "transmissionsource"
            )
        {
            return Err("unsupported nested local or reference".into());
        }
        let key = format!("uwFrame{}v{}", self.sites.len(), aliases.len());
        if aliases.insert(var.into(), key.clone()).is_some() {
            return Err("ambiguous helper local".into());
        }
        let decl = format!("{ty}{shape} {key};");
        self.charge(&decl)?;
        self.declarations.push(decl);
        Ok(key)
    }

    fn specialize(
        &mut self,
        name: &str,
        definition: &Definition,
        args: &[&str],
        dest: Option<&str>,
    ) -> Result<String, String> {
        let (kind, signature, body) = definition;
        let ts = stream(body)?;
        if ts.len() > 2 && ts[0].text == "return" && ts[1].text == ";" {
            return Err("unreachable helper body".into());
        }
        let params = arguments(signature)?;
        if params.len() != args.len() || (kind != "void" && !generic(kind)) {
            return Err("unsupported helper signature".into());
        }
        if kind == "void" && dest.is_some() {
            return Err("cannot assign the result of a void helper".into());
        }
        // The editor permits a value-returning function as an action. A
        // discarded result must still evaluate its expression exactly once,
        // including on early exits from inside a suspended loop.
        let discarded = if kind != "void" && dest.is_none() {
            Some(self.temporary(kind)?)
        } else {
            None
        };
        let dest = dest.or(discarded.as_deref());
        let mut aliases = HashMap::new();
        for (param, arg) in params.into_iter().zip(args) {
            let (ty, var) = parameter(param).ok_or("unsupported nested local or reference")?;
            if ty == "int"
                && matches!(arg.trim(), "c_timeReal" | "c_timeGame" | "c_timeAI")
                && clock_parameter(body, var)?
            {
                if aliases.insert(var.into(), arg.trim().into()).is_some() {
                    return Err("ambiguous helper parameter".into());
                }
                continue;
            }
            let key = self.declare(&mut aliases, ty, var, "")?;
            self.emit(format!("{key} = {arg};"))?
        }
        let mut initial = vec![];
        let mut statements = vec![];
        for line in canonical(&parse(body)?)? {
            let raw = line.strip_prefix("const ").unwrap_or(&line);
            if raw.trim().is_empty() {
                continue;
            }
            if statements.is_empty() {
                if let Some(local) = locals::declaration(raw)? {
                    let default = locals::default_value(local.kind);
                    if local.shape.is_empty() {
                        let value = local.value.or(default).ok_or_else(|| {
                            format!("nested local needs an explicit default {}", local.kind)
                        })?;
                        let key = self.declare(&mut aliases, local.kind, local.name, "")?;
                        initial.push(format!("{key} = {};", locals::rename(value, &aliases)?));
                        continue;
                    } else if let (Some(value), None) = (default, local.value) {
                        let key =
                            self.declare(&mut aliases, local.kind, local.name, &local.shape)?;
                        for cell in indices(&local.shape)? {
                            initial.push(format!("{key}{cell} = {value};"))
                        }
                        continue;
                    }
                }
            }
            statements.push(raw.to_owned())
        }
        initial.push(locals::rename(&statements.join("\n"), &aliases)?);
        let mut text = initial.join("\n");
        let ts = stream(&text)?;
        let returns = ts
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == "return")
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if returns.is_empty() && dest.is_some() {
            return Err("missing final helper result".into());
        }
        if returns.len() == 1
            && (returns[0] == 0 || ts[returns[0] - 1].line != ts[returns[0]].line)
            && ts.last().unwrap().text == ";"
            && !ts[returns[0]..ts.len() - 1].iter().any(|t| t.text == ";")
        {
            let pos = ScalarText::new(&text).byte(ts[returns[0]].start);
            let expression = text[pos + 6..].trim_start();
            if (expression == ";") == dest.is_some() {
                return Err("invalid helper result".into());
            }
            let tail = dest
                .map(|var| format!("{var} = {expression}"))
                .unwrap_or_default();
            text.truncate(pos);
            text.push_str(&tail);
        } else if !returns.is_empty() {
            let exit = format!("__uwExit{}", aliases.len());
            let flag = self.declare(&mut aliases, "bool", &exit, "")?;
            text = exits::scope(&text, dest, &flag)?;
        }
        if stream(&text)?
            .iter()
            .any(|t| t.text == "TriggerExecuteWait")
        {
            return Err(format!("unsupported helper body {name}"));
        }
        for stmt in text.lines() {
            if locals::declaration(stmt)?.is_some() {
                return Err(format!("unsupported helper body {name}"));
            }
        }
        Ok(text)
    }

    // Materialize every argument if any argument suspends. This preserves
    // left-to-right evaluation even for side effects in earlier arguments.
    fn nested(
        &mut self,
        name: &str,
        signature: &str,
        args: &[&str],
        dest: Option<&str>,
    ) -> Result<Vec<String>, String> {
        let params = arguments(signature)?;
        if params.len() != args.len() {
            return Err("argument count mismatch".into());
        }
        let mut setup = vec![];
        let mut vars = vec![];
        for (spec, value) in params.into_iter().zip(args) {
            let (ty, _) = parameter(spec)
                .filter(|(t, _)| generic(t) || *t == "playergroup")
                .ok_or("unsupported nested argument type")?;
            let temp = self.temporary(ty)?;
            setup.push(format!("{temp} = {value};"));
            vars.push(temp);
        }
        let assign = dest.map(|v| format!("{v} = ")).unwrap_or_default();
        setup.push(format!("{assign}{name}({});", vars.join(",")));
        Ok(setup)
    }
}

fn first_helper<'a>(line: &'a str, helpers: &Helpers) -> Result<Option<&'a str>, String> {
    Ok(stream(line)?
        .windows(2)
        .find(|w| w[1].text == "(" && helpers.contains_key(w[0].text))
        .map(|w| w[0].text))
}

struct Frame {
    parent: Option<String>,
    lines: std::vec::IntoIter<String>,
}
impl Frame {
    fn new(parent: Option<String>, lines: Vec<String>) -> Self {
        Self {
            parent,
            lines: lines.into_iter(),
        }
    }
}

pub fn expand(
    body: &str,
    helpers: &Helpers,
    mut defer: impl FnMut(&str, &[&str], Option<&str>, bool) -> Result<Option<String>, String>,
) -> Result<(String, Sites), String> {
    let (pre, actions) =
        crate::frames::action_section::actions(body).ok_or("custom action section")?;
    let (declarations, normalized) = locals::hoist(&canonical(&parse(actions)?)?.join("\n"))?;
    let mut local_indices = Names::new();
    for line in pre.lines().chain(declarations.iter().map(String::as_str)) {
        if let Some(local) = locals::declaration(line)? {
            if matches!(local.kind, "int" | "byte")
                && local.shape.is_empty()
                && local.value.is_none()
            {
                local_indices.insert(local.name.into());
            }
        }
    }
    let mut state = Expansion {
        declarations,
        ..Default::default()
    };
    let mut active = Names::new();
    let root = format!("\n{normalized}")
        .lines()
        .map(String::from)
        .collect();
    let mut stack = vec![Frame::new(None, root)];
    while let Some(frame) = stack.last_mut() {
        let Some(line) = frame.lines.next() else {
            if let Some(parent) = stack.pop().unwrap().parent {
                active.remove(&parent);
            }
            continue;
        };
        let Some(name) = first_helper(&line, helpers)? else {
            state.emit(line)?;
            continue;
        };
        let temp = format!("uwEval{}", state.temps + 1);
        if let Some((kind, assign, rest)) = expressions::first(
            &line,
            |n| helpers.get(n).map(|d| d.0.clone()),
            &temp,
            &local_indices,
        )? {
            state.temporary(&kind)?;
            stack.push(Frame::new(None, vec![assign, rest]));
            continue;
        }
        let tokens = stream(&line)?;
        let dest =
            (tokens[0].kind == Kind::Name && tokens[1].text == "=").then_some(tokens[0].text);
        let index = if dest.is_some() { 2 } else { 0 };
        if tokens[index].text != name || tokens[index + 1].text != "(" {
            return Err("suspending expression".into());
        }
        let text = ScalarText::new(&line);
        let args = arguments(text.slice(tokens[index + 1].end, tokens[tokens.len() - 2].start))?;
        let def = &helpers[name];
        let mut nested = false;
        for arg in &args {
            if first_helper(arg, helpers)?.is_some() {
                nested = true;
                break;
            }
        }
        if nested {
            stack.push(Frame::new(None, state.nested(name, &def.1, &args, dest)?));
            continue;
        }
        let recursive = active.contains(name);
        if let Some(code) = defer(name, &args, dest, recursive)? {
            for stmt in code.lines() {
                state.emit(stmt.to_owned())?
            }
            continue;
        }
        if recursive {
            return Err(format!("recursive call to {name}"));
        }
        state.charge(&line)?;
        active.insert(name.into());
        state.sites.push((name.into(), stack.len()));
        let body = state.specialize(name, def, &args, dest)?;
        stack.push(Frame::new(
            Some(name.into()),
            body.lines().map(String::from).collect(),
        ));
    }
    Ok((
        format!(
            "{}\n{pre}// Actions{}",
            state.declarations.join("\n"),
            state.output.join("\n")
        ),
        state.sites,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn helper_clock_literal_is_specialized_only_for_proven_wait_arguments() {
        let body = "Wait(1, clock);if(fast){Wait(0.0,clock);}";
        assert!(clock_parameter(body, "clock").unwrap());
        assert!(!clock_parameter(&format!("clock=2;{body}"), "clock").unwrap());
        assert!(!clock_parameter("Wait(1, clock+1);", "clock").unwrap());
        let helpers = Helpers::from([(
            "Delay".into(),
            ("void".into(), "int clock".into(), body.into()),
        )]);
        let (source, _) = expand("// Actions\nDelay(c_timeReal);", &helpers, |_, _, _, _| {
            Ok(None)
        })
        .unwrap();
        assert_eq!(source.matches("c_timeReal").count(), 2);
    }
    #[test]
    fn discarded_result_preserves_both_side_effecting_return_paths() {
        let helpers = Helpers::from([(
            "Act".into(),
            (
                "bool".into(),
                "bool early".into(),
                "if(early){return First();} Wait(1,c_timeGame);return Second();".into(),
            ),
        )]);
        let (body, sites) = expand(
            "// Actions\nAct(Choose()); Continue();",
            &helpers,
            |_, _, _, _| Ok(None),
        )
        .unwrap();
        assert_eq!(sites.len(), 1);
        assert!(body.contains("bool uwEval1;"));
        for expression in ["Choose()", "First()", "Second()", "Continue()"] {
            assert_eq!(body.matches(expression).count(), 1);
        }
        assert!(body.find("Second()").unwrap() < body.find("Continue()").unwrap());
        assert!(!body.contains("return "));
    }
    #[test]
    fn argument_order_and_early_exit() {
        let helpers = Helpers::from([
            (
                "Later".into(),
                (
                    "int".into(),
                    "int x".into(),
                    "Wait(1,c_timeGame);return x;".into(),
                ),
            ),
            (
                "Pair".into(),
                (
                    "void".into(),
                    "int a,int b".into(),
                    "while(a>0){if(b==1){return;} a-=1;} Wait(2,c_timeGame);".into(),
                ),
            ),
        ]);
        let (out, sites) = expand(
            "// Actions\nPair(Next(), Later(4));",
            &helpers,
            |_, _, _, _| Ok(None),
        )
        .unwrap();
        assert_eq!(sites.len(), 2);
        assert!(out.find("Next()").unwrap() < out.find("Wait(1").unwrap());
        assert_eq!(out.matches("Next()").count(), 1);
        assert!(out.contains("if (uwFrame2v2)"));
    }
    #[test]
    fn recursive_frame_has_one_deferred_edge() {
        let helpers = Helpers::from([(
            "Again".into(),
            (
                "void".into(),
                "".into(),
                "Wait(1,c_timeGame);Again();".into(),
            ),
        )]);
        let (out, sites) = expand("// Actions\nAgain();", &helpers, |_, _, _, recursive| {
            Ok(recursive.then(|| "Schedule();".into()))
        })
        .unwrap();
        assert_eq!(sites.len(), 1);
        assert_eq!(out.matches("Schedule();").count(), 1);
    }
}
