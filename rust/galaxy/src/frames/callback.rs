//! Separate condition checks from resumable Galaxy entry actions. Statement
//! ranges stay in preorder, so lifting an action block never drops a child.
use super::{
    barriers::{fold, Constants},
    entry,
};
use crate::{
    calls::Syntax,
    source::ScalarText,
    statements::{canonical_range, parse, Row},
    tokens, Kind,
};
use std::collections::HashSet;
pub type Body = (String, String, String);
#[derive(Default)]
struct Prefix {
    declarations: Vec<String>,
    names: HashSet<String>,
    initial: Vec<String>,
}

fn simple(value: &str) -> bool {
    let number = value.strip_prefix('-').unwrap_or(value);
    let decimal = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    decimal(number)
        || number
            .split_once('.')
            .is_some_and(|(a, b)| decimal(a) && decimal(b))
        || value.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
            && value.chars().all(crate::word)
}

fn declaration(line: &str) -> Option<(&str, &str, Option<&str>)> {
    let syntax = Syntax::parse(line).ok()?;
    let t = &syntax.items;
    if t.last()?.text != ";" || t[0].kind != Kind::Name || t[0].text == "return" {
        return None;
    }
    let constant = t[0].text == "const";
    let first = usize::from(constant);
    let mut i = first;
    if constant && !matches!(t.get(i)?.text, "fixed" | "int" | "bool") {
        return None;
    }
    i += 1;
    while !constant
        && t.get(i)?.text == "["
        && t.get(i + 1)?.text.bytes().all(|c| c.is_ascii_digit())
        && t.get(i + 2)?.text == "]"
    {
        i += 3;
    }
    if t.get(i)?.kind != Kind::Name {
        return None;
    }
    let view = ScalarText::new(line);
    let kind = view.slice(t[first].start, t[i - 1].end);
    let init = match t.get(i + 1)?.text {
        ";" if i + 2 == t.len() => None,
        "=" if i + 3 < t.len() => Some(view.slice(t[i + 2].start, t[t.len() - 2].end)),
        _ => return None,
    };
    if constant && !init.is_some_and(simple) {
        return None;
    }
    Some((kind, t[i].text, init))
}

impl Prefix {
    fn collect(
        &mut self,
        rows: &[Row],
        pos: &mut usize,
        before: bool,
        private: bool,
        constants: &Constants,
    ) -> Result<(), String> {
        while let Some((line, _, None)) = rows.get(*pos) {
            let folded = (!constants.is_empty() && line.contains('['))
                .then(|| fold(line, constants, true))
                .flatten();
            let Some((kind, name, init)) = declaration(folded.as_deref().unwrap_or(line)) else {
                break;
            };
            if let Some(value) = init {
                // The cleanup adapter consumes one already-captured argument.
                // All other executable initializers must stay behind the guard.
                let cleanup = private
                    && kind == "actor"
                    && value
                        .strip_prefix("UMSW47_CleanupOwner(")
                        .and_then(|v| v.strip_suffix(')'))
                        .is_some_and(|s| !s.is_empty() && s.chars().all(crate::word));
                if before && !cleanup && !simple(value) {
                    return Err("side effects before the action guard".into());
                }
                self.initial.push(format!("{name} = {value};"));
            }
            self.declarations.push(format!("{kind} {name};"));
            self.names.insert(name.into());
            *pos += 1;
        }
        Ok(())
    }
}
fn compact(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

pub fn lower(
    kind: &str,
    args: &str,
    body: &str,
    private: bool,
    preamble: Option<Body>,
    constants: &Constants,
) -> Result<Body, String> {
    let (check, run) = entry::flags(kind, args).map_err(|_| "unexpected trigger signature")?;
    let mut rows = parse(preamble.as_ref().map_or(body, |p| &p.0))?;
    let mut pos = 0;
    let mut prefix = Prefix::default();
    let mut checks = vec![];
    if preamble.is_none() {
        while let Some((line, _, Some(end))) = rows.get(pos) {
            if compact(line) != format!("if({check})") {
                break;
            }
            checks.extend(canonical_range(&rows, pos, *end)?);
            pos = *end;
        }
    }
    prefix.collect(&rows, &mut pos, true, private, constants)?;
    let preamble_absent = preamble.is_none();
    let guarded = !private && preamble_absent;
    if let Some((_, conditions, tail)) = preamble {
        for token in tokens(&conditions) {
            if prefix
                .names
                .contains(token.map_err(|e| e.to_string())?.text)
            {
                return Err("condition reads a local initializer".into());
            }
        }
        if !conditions.is_empty() {
            checks.push(conditions);
        }
        for (line, _, end) in &rows[pos..] {
            let Some((lhs, _)) = line.split_once('=') else {
                return Err("non-local prologue".into());
            };
            if !prefix.names.contains(lhs.trim()) || end.is_some() {
                return Err("non-local prologue".into());
            }
            prefix.initial.push(line.clone());
        }
        rows = parse(&tail)?;
        pos = 0;
    }
    let Some((line, _, stop)) = rows.get(pos) else {
        return Err("empty callback".into());
    };
    // A private eventless callback may still contain the standard editor
    // action gate. Dispatch already evaluates it before entering the worker.
    let condition = compact(line);
    let optional_gate = private
        && preamble_absent
        && (condition == format!("if(!{run})") || condition == format!("if({run})"));
    if guarded || optional_gate {
        let error = "custom conditions or side effects before the action guard";
        let end = stop.ok_or(error)?;
        if condition == format!("if({run})")
            && end + 1 == rows.len()
            && rows[end].0 == "return true;"
        {
            // The final return follows this block immediately in preorder.
            pos += 1;
        } else if condition == format!("if(!{run})")
            && end == pos + 2
            && rows[pos + 1].0 == "return true;"
        {
            pos = end;
        } else {
            return Err(error.into());
        }
    }
    prefix.collect(&rows, &mut pos, false, private, constants)?;
    let mut tail = prefix.initial;
    tail.extend(canonical_range(&rows, pos, rows.len())?);
    if tail.last().is_none_or(|s| s != "return true;") {
        return Err("custom return value".into());
    }
    let actions = tail.join("\n");
    for token in tokens(&actions) {
        let t = token.map_err(|e| e.to_string())?;
        if t.text == check || t.text == run {
            return Err("callback depends on invocation flags or identity".into());
        }
    }
    let mut output = prefix.declarations;
    output.extend([
        "// Actions".into(),
        "if (!runActions) { return true; }".into(),
        actions,
    ]);
    Ok((run, output.join("\n"), checks.join("\n    ")))
}
pub fn prototypes(owners: &[u32], dispatch: &str) -> String {
    let guard = owners
        .iter()
        .any(|id| dispatch.contains(&format!("return UMSW_Enter{id}(")));
    owners
        .iter()
        .map(|id| {
            if guard {
                format!("bool UMSW_Enter{id}(bool testConds,bool runActions);\n")
            } else {
                format!("bool UMSW_Run{id}();\n")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn body(src: &str) -> Result<Body, String> {
        lower(
            "bool",
            "bool check, bool go",
            src,
            false,
            None,
            &Constants::from([("K".into(), 3)]),
        )
    }
    #[test]
    fn private_actions_accept_only_exact_flag_guards() {
        let lower_private = |s| {
            lower(
                "bool",
                "bool test, bool run",
                s,
                true,
                None,
                &Constants::new(),
            )
        };
        for body in [
            "if(!run){return true;} Wait(1,1); return true;",
            "if(run){Wait(1,1);} return true;",
            "Wait(1,1); return true;",
        ] {
            let (_, worker, _) = lower_private(body).unwrap();
            assert_eq!(worker.matches("Wait(").count(), 1);
        }
        assert!(lower_private("if(!run){Grant();return true;} Wait(1,1);return true;").is_err());
        assert!(lower_private("if(!run){return true;} Use(run);return true;").is_err());
    }
    #[test]
    fn guarded_call_effect_occurs_once() {
        let src="if(check){if(!Eligible()){return false;}} if(go){int[K] a; int i=Next(); if (i>0){Wait(1,c_timeGame);} Give(a[i]);} return true;";
        let (run, worker, checks) = body(src).unwrap();
        assert_eq!(run, "go");
        assert_eq!(worker.matches("Next()").count(), 1);
        assert!(worker.starts_with("int[3] a;\nint i;"));
        assert!(checks.contains("Eligible") && !worker.contains("Eligible"));
        assert_eq!(worker.matches("Give(").count(), 1);
    }
    #[test]
    fn reject_side_effect_in_a_condition_only_execution() {
        assert_eq!(
            body("int n=Grant(); if(!go){return true;} return true;").unwrap_err(),
            "side effects before the action guard"
        );
        assert!(body("if(!go){return true;} Use(check); return true;").is_err());
        assert!(body("if(!go){return true;} Use(\"check\");return true;").is_ok());
    }
}
