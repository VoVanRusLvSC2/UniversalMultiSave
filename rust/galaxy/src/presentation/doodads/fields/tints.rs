//! Follow a doodad parameter through every call of a record constructor.
//! A nullable slot requires a closed placement set and a single kind of
//! writer. Tints require synchronous initialization. Animations can also
//! restore the explicit absence of a default-channel override.
use super::{binding_key, once, tokens, Ids, View, Words};
use std::ops::Range;
mod opacity;
use opacity::Opacity;

pub const ANIMATION: &str = "AnimationField56\tdoodad\t";
pub(super) const TAG: &str = "TintField52\tdoodad\t";

fn positive(word: &str) -> Option<i32> {
    let id = word.parse::<i32>().ok()?;
    (id > 0 && word == id.to_string()).then_some(id)
}

impl<'a> View<'a> {
    fn arguments(&self, open: usize) -> Option<Vec<Range<usize>>> {
        if self.w.get(open) != Some(&"(") {
            return None;
        }
        let mut start = open + 1;
        let mut result = Vec::new();
        let mut cursor = start;
        while cursor <= self.pairs[open] {
            if matches!(self.w[cursor], "," | ")") {
                if start == cursor {
                    return None;
                }
                result.push(start..cursor);
                start = cursor + 1;
            }
            cursor = self.pairs[cursor].max(cursor) + 1;
        }
        Some(result)
    }

    fn functions(&self) -> impl Iterator<Item = (usize, Range<usize>)> + '_ {
        self.w.windows(3).enumerate().filter_map(|(i, head)| {
            if head[0] != "void" || head[2] != "(" {
                return None;
            }
            let body = self.pairs[i + 2] + 1;
            (self.w.get(body) == Some(&"{")).then(|| (i + 1, body..self.pairs[body] + 1))
        })
    }

    fn tint_action(&self, helper: &str) -> Option<()> {
        let w = self.w;
        let mut functions = self.functions().filter(|(i, _)| w[*i] == helper);
        let (name, body) = functions.next()?;
        let &["(", "doodad", target, ",", "color", rgb, ",", "fixed", hdr, ")"] =
            &w[name + 1..body.start]
        else {
            return None;
        };
        if functions.next().is_some() || target == rgb || target == hdr || rgb == hdr {
            return None;
        }
        let expected =
            format!("{{ if (({target}!=null)) {{ UMSD47_Tint({target},{rgb},{hdr}); }} }}");
        (w[body] == tokens(&expected).ok()?).then_some(())
    }

    // Only the argument at the identified parameter position is a source.
    // Other positions on this same call often initialize adjacent members.
    fn origins(
        &self,
        assignment: usize,
        skip: &[Range<usize>],
        opacity: &mut Opacity,
    ) -> Option<Ids> {
        let w = self.w;
        let (name, body) = self.functions().find(|(_, b)| b.contains(&assignment))?;
        let params = self.arguments(name + 1)?;
        let param = w[assignment];
        let index = params
            .iter()
            .position(|r| w[r.clone()] == ["doodad", param])?;
        if w[body].iter().filter(|s| **s == param).count() != 1 {
            return None;
        }
        let mut origins = Ids::new();
        let mut accepted = std::collections::BTreeSet::new();
        let mut calls = Vec::new();
        let mut writers = std::collections::BTreeSet::new();
        for (i, &word) in w.iter().enumerate() {
            if word != w[name] || i == name {
                continue;
            }
            let args = self.arguments(i + 1)?;
            if args.len() != params.len() {
                return None;
            }
            if i > 0 && w[i - 1] == "void" {
                if w.get(self.pairs[i + 1] + 1) != Some(&";")
                    || args
                        .iter()
                        .zip(&params)
                        .any(|(a, b)| w[a.clone()] != w[b.clone()])
                {
                    return None;
                }
                continue;
            }
            let arg = args[index].clone();
            match &w[arg.clone()] {
                ["null"] => {}
                ["DoodadFromId", "(", n, ")"] => {
                    if !origins.insert(positive(n)?) {
                        return None;
                    }
                    accepted.insert(arg.start);
                    let end = self.pairs[i + 1] + 1;
                    if w.get(end) != Some(&";") {
                        return None;
                    }
                    calls.push((positive(n)?, end + 1));
                }
                _ => return None,
            }
        }
        if origins.is_empty() {
            return None;
        }
        // Only a jointly witnessed presentation command may use another
        // literal alias. Include generated wait workers in the check.
        for (i, &word) in w.iter().enumerate() {
            if word != "DoodadFromId"
                || self.journal[i]
                || accepted.contains(&i)
                || skip.iter().any(|r| r.contains(&i))
            {
                continue;
            }
            let ["DoodadFromId", "(", n, ")", ..] = w[i..] else {
                return None;
            };
            let id = positive(n)?;
            if origins.contains(&id) {
                writers.insert((id, opacity.observe(w, i, id)?));
            }
        }
        opacity.complete(&writers, &calls)?;
        Some(origins)
    }

    // The writer initializes this same record synchronously. An unassigned
    // slot may be null, but a newly published handle cannot rely on some
    // later event to establish the first journal value.
    fn initializes(&self, write: usize, reads: &[usize]) -> Option<()> {
        let w = self.w;
        let root = w[write];
        let index = w[write + 2];
        if w[write + 3] != "]" {
            return None;
        }
        let mut next = write + 9;
        // Adjacent writes may initialize siblings. No index change, branch
        // or call can intervene before the shared initialization routine.
        while w.get(next) == Some(&root) {
            let &[_, "[", counter, "]", ".", _, "=", _, ";"] = w.get(next..next + 9)? else {
                return None;
            };
            if counter != index {
                return None;
            }
            next += 9;
        }
        let &[function, "(", argument, ")", ";"] = w.get(next..next + 5)? else {
            return None;
        };
        if argument != index {
            return None;
        }
        let mut definitions = self.functions().filter(|(i, _)| w[*i] == function);
        let (name, body) = definitions.next()?;
        let &["(", "int", formal, ")"] = &w[name + 1..body.start] else {
            return None;
        };
        if definitions.next().is_some() {
            return None;
        }
        let read = *reads.iter().find(|i| body.contains(i))?;
        if w[read + 2] != formal || w[read + 3] != "]" {
            return None;
        }
        for i in body.start + 1..read {
            if matches!(
                w[i],
                "if" | "return"
                    | "for"
                    | "while"
                    | "switch"
                    | "break"
                    | "continue"
                    | "Wait"
                    | "UMSW_Park"
            ) || (w[i] == formal
                && matches!(w[i + 1], "=" | "+=" | "-=" | "*=" | "/=" | "++" | "--"))
            {
                return None;
            }
        }
        Some(())
    }

    fn tint_namespace(&self, ids: &Ids) -> Option<&'a str> {
        let mut matched = Ids::new();
        let mut namespace = None;
        for (i, seq) in self.w.windows(14).enumerate() {
            if !self.journal[i] {
                continue;
            }
            let &["if", "(", "site", "==", "DoodadFromId", "(", n, ")", ")", "{", "return", key, ";", "}"] =
                seq
            else {
                continue;
            };
            let id = positive(n)?;
            if !ids.contains(&id) {
                continue;
            }
            let prefix = key
                .strip_prefix("\"UMS.DD47.")?
                .strip_suffix(&format!(".{n}\""))?;
            if !matched.insert(id)
                || !valid_namespace(prefix)
                || namespace.replace(prefix).is_some_and(|p| p != prefix)
            {
                return None;
            }
        }
        if matched != *ids {
            return None;
        }
        namespace
    }

    pub(super) fn record(&self, path: &str, width: &str, skip: &[Range<usize>]) -> Option<String> {
        let want = tokens(path).ok()?;
        let &[root, "[", "i0", "]", ".", leaf] = want.as_slice() else {
            return None;
        };
        // Never allow a map variable to shadow the generated local names.
        if matches!(root, "phase" | "index" | "value" | "slot" | "journal") {
            return None;
        }
        let w = self.w;
        let mut declared = false;
        let mut reads = Vec::new();
        let mut assignment = None;
        let mut wrapper = None;
        let mut commands = Ids::new();
        for (i, &word) in w.iter().enumerate() {
            if word != root || skip.iter().any(|r| r.contains(&i)) {
                continue;
            }
            if i == 0 || w[i - 1] == "." {
                return None;
            }
            if w[i - 1] == "]" && w.get(i + 1) == Some(&";") && !declared {
                declared = true;
                continue;
            }
            if w.get(i + 1) != Some(&"[") {
                return None;
            }
            let dot = self.pairs[i + 1] + 1;
            if w.get(dot) != Some(&".") {
                return None;
            }
            if *w.get(dot + 1)? != leaf {
                continue;
            }
            let end = dot + 2;
            match w.get(end..)? {
                ["=", _, ";", ..] if matches!(w[i - 1], "{" | "}" | ";") => {
                    if assignment.replace((i, end + 1)).is_some() {
                        return None;
                    }
                }
                [",", ..]
                    if i >= 2 && w[i - 1] == "(" && w.get(self.pairs[i - 1] + 1) == Some(&";") =>
                {
                    let helper = w[i - 2];
                    if wrapper.replace(helper).is_some_and(|v| v != helper) {
                        return None;
                    }
                    let args = self.arguments(i - 1)?;
                    if helper == "UMSD47_Animation" {
                        let [_, action] = args.as_slice() else {
                            return None;
                        };
                        let &[id] = &w[action.clone()] else {
                            return None;
                        };
                        commands.insert(positive(id)?);
                    } else if args.len() != 3 {
                        return None;
                    }
                    reads.push(i);
                }
                _ => return None,
            }
        }
        if !declared {
            return None;
        }
        let (write, param) = assignment?;
        if commands.is_empty() {
            self.tint_action(wrapper?)?;
            once(w, galaxy!("DoodadTint")).ok()?;
            self.initializes(write, &reads)?;
        }
        let actions = reads.len();
        let mut opacity = Opacity::default();
        let ids = self.origins(param, skip, &mut opacity)?;
        let namespace = self.tint_namespace(&ids)?;
        let csv = ids.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
        if !commands.is_empty() {
            // Animated fields may start with no override. Reject other literal
            // writers, including opacity commands belonging to a tint family.
            if !opacity.suffix().is_empty() {
                return None;
            }
            let allowed = commands
                .iter()
                .map(i32::to_string)
                .collect::<Vec<_>>()
                .join(",");
            return Some(format!(
                "{ANIMATION}{path}\t{width}\t{csv}\t{actions}\t{namespace}\t{allowed}"
            ));
        }
        Some(format!(
            "{TAG}{path}\t{width}\t{csv}\t{actions}\t{namespace}{}",
            opacity.suffix()
        ))
    }
}

fn valid_namespace(prefix: &str) -> bool {
    prefix.len() == 12 && prefix.bytes().all(|b| b.is_ascii_hexdigit())
}

pub struct Code {
    pub body: String,
    pub capture: String,
    pub check: String,
    pub restore: String,
}

pub fn record_code(row: &str) -> Result<Option<Code>, String> {
    let animation = row.starts_with(ANIMATION);
    let Some(data) = row
        .strip_prefix(ANIMATION)
        .or_else(|| row.strip_prefix(TAG))
    else {
        return Ok(None);
    };
    let fields = data.split('\t').collect::<Vec<_>>();
    let &[path, width, ids, actions, namespace, ref extra @ ..] = fields.as_slice() else {
        return Err("Invalid tint receipt".into());
    };
    if !valid_namespace(namespace) || positive(width).is_none() || positive(actions).is_none() {
        return Err("Invalid tint domain".into());
    }
    let parts = tokens(path)?;
    if !matches!(parts.as_slice(), [_, "[", "i0", "]", ".", _]) || parts.concat() != path {
        return Err("Invalid tint path".into());
    }
    let key = binding_key(path, "doodad");
    let (prefix, property) = if animation {
        ("UMSF56_Anim", "animation")
    } else {
        ("UMSF52_Tint", "tint")
    };
    let name = format!("{prefix}{key}");
    let mut cases = Vec::new();
    let mut previous = 0;
    let mut domain = Ids::new();
    for token in ids.split(',') {
        let id = positive(token).ok_or("Invalid tint placement")?;
        if id <= previous {
            return Err("Invalid tint ordering".into());
        }
        previous = id;
        domain.insert(id);
        cases.push(format!(r#"            if (value==DoodadFromId({id})) {{ journal="UMS.DD47.{namespace}.{id}"; }}"#));
    }
    let template = if animation {
        let &[list] = extra else {
            return Err("Missing placed actions".into());
        };
        let mut actions = Vec::new();
        let mut prior = 0;
        for token in list.split(',') {
            let action = positive(token).ok_or("Invalid placed action")?;
            if action <= prior {
                return Err("Invalid placed action order".into());
            }
            prior = action;
            actions.push(format!("action=={action}"));
        }
        let allowed = domain
            .iter()
            .map(|id| format!("value==DoodadFromId({id})"))
            .collect::<Vec<_>>();
        let places = domain
            .iter()
            .map(|id| {
                format!(
                    r#"    if (!{name}Slot("UMS.DD47.{namespace}.{id}",phase)) {{ return false; }}"#
                )
            })
            .collect::<Vec<_>>();
        galaxy!("DoodadAnimationField56")
            .replace("@placements", &places.join("\n"))
            .replace("@allowed", &allowed.join(" || "))
            .replace("@actions", &actions.join(" || "))
    } else {
        let opacity = Opacity::parse(extra, &domain).ok_or("Invalid opacity placement")?;
        opacity.emit(&key, namespace, &mut cases) + galaxy!("DoodadTintField52")
    };
    let body = template
        .replace("@name", &name)
        .replace("@width", width)
        .replace("@path", &path.replace("[i0]", "[index]"))
        .replace("@key", &key)
        .replace("@cases", &cases.join("\n"));
    let call = |phase, flag| {
        format!(
            r#"if (!{name}({phase})) {{ DataTableSetString(true,"UMS.{flag}","Invalid placed {property} {key}"); return false; }}"#
        )
    };
    Ok(Some(Code {
        body,
        capture: call(0, "Block"),
        check: call(1, "Block"),
        restore: call(2, "VerifyError"),
    }))
}

fn hook(
    view: &View,
    words: Words,
    name: &str,
    call: &str,
    after: Option<&str>,
) -> Result<(), String> {
    let mut defs = words.windows(3).enumerate().filter_map(|(i, w)| {
        if w != ["bool", name, "("] {
            return None;
        }
        let start = view.pairs[i + 2] + 1;
        if words.get(start) != Some(&"{") {
            return None;
        }
        Some(start..view.pairs[start])
    });
    let body = defs
        .next()
        .filter(|_| defs.next().is_none())
        .ok_or_else(|| format!("Missing or repeated tint phase {name}"))?;
    let at = once(words, call)?;
    if !body.contains(&at.start) || at.end > body.end {
        return Err(format!("Misplaced tint check {name}"));
    }
    if let Some(io) = after {
        let prior = once(words, io)?;
        if !body.contains(&prior.start) || prior.end > at.start {
            return Err(format!("Tint hook precedes journal {name}"));
        }
    }
    Ok(())
}

pub(super) fn verify(
    view: &View,
    words: Words,
    row: &str,
    code: Code,
    path: &str,
    width: &str,
    skips: [Range<usize>; 2],
) -> Result<Ids, String> {
    let helper = once(words, &code.body)?;
    let [save, load] = skips;
    let mut skipped = vec![save, load, helper];
    let parts = row.split('\t').collect::<Vec<_>>();
    let domain = parts[4].split(',').filter_map(positive).collect();
    if !row.starts_with(ANIMATION) {
        let opacity = Opacity::parse(&parts[7..], &domain).ok_or("Invalid opacity proof")?;
        skipped.extend(opacity.replay(words, &view.pairs)?);
    }
    if view.record(path, width, &skipped).as_deref() != Some(row) {
        return Err(format!("Untracked record placement {path}"));
    }
    hook(
        view,
        words,
        "UMS_AutoCapture",
        &code.capture,
        Some("UMSD47_IO(true);"),
    )?;
    hook(view, words, "UMS_AutoCheckFields", &code.check, None)?;
    hook(
        view,
        words,
        "UMS_AutoApply",
        &code.restore,
        Some("UMSD47_IO(false);"),
    )?;
    row.split('\t')
        .nth(4)
        .ok_or("Missing tint IDs")?
        .split(',')
        .map(|s| positive(s).ok_or_else(|| "Invalid tint ID".into()))
        .collect()
}

#[cfg(test)]
mod tests;
