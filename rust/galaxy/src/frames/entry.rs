//! Evaluate event responses and author initializers only on fresh entry.
//! Restored workers must not read the loading player's current event.
use super::sections;
use crate::{calls::Syntax, codecs, effects::Effects, liveness::locals::indices, tokens, Kind};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("FrameEntry")));
type Fields = Vec<(String, String, String)>;
type Inputs = Vec<(String, (String, Vec<String>))>;
type Rewrites = Vec<(usize, usize, String)>;

pub fn player_response(var: &str) -> bool {
    let Some(event) = var.strip_prefix("uw") else {
        return false;
    };
    matches!(
        event.split('_').next().unwrap(),
        "EventPlayer"
            | "EventUnitDamageSourcePlayer"
            | "EventUnitOwnerNew"
            | "EventUnitOwnerOld"
            | "EventUnitHealLaunchPlayer"
            | "EventResourceTradeRecipient"
            | "EventPlayerEffectUsedUnitOwner"
            | "EventPingUnitControlPlayer"
            | "EventPingUnitUpkeepPlayer"
    )
}

fn generic(kind: &str) -> bool {
    codecs::TYPES.iter().any(|(t, _)| *t == kind)
}

#[derive(Default)]
pub struct Catalog(HashMap<String, Vec<String>>);
impl Catalog {
    pub fn from_json(json: &str) -> Result<Self, String> {
        let catalog: HashMap<String, Value> =
            serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut signatures = HashMap::new();
        for (name, row) in catalog {
            if !name.starts_with("Event")
                || matches!(
                    name.as_str(),
                    "EventConversation"
                        | "EventConversationReply"
                        | "EventCutsceneId"
                        | "EventPurchaseMade"
                        | "EventUnitInventoryItemContainer"
                )
                || row["sdk"] != row["editor97563"]
            {
                continue;
            }
            let Some(kind) = row["sdk"].get(0).and_then(Value::as_str) else {
                continue;
            };
            if generic(kind) || kind == "region" {
                let args = serde_json::from_value(row["sdk"].clone()).map_err(|e| e.to_string())?;
                signatures.insert(name, args);
            }
        }
        Ok(Self(signatures))
    }

    pub fn capture(&self, source: &str, direct_timer: bool) -> Result<(String, Fields), String> {
        let syntax = Syntax::parse(source)?;
        let mut vars = HashSet::new();
        let mut fields = vec![];
        let mut edits = Rewrites::new();
        let text = ScalarText::new(source);
        for call in syntax.calls("Event") {
            if direct_timer && call.name == "EventTimer" && call.spans.is_empty() {
                continue;
            }
            let types = self
                .0
                .get(call.name)
                .filter(|v| v.len() == call.spans.len() + 1)
                .ok_or_else(|| format!("unsupported event context {}", call.name))?;
            let mut key = format!("uw{}", call.name);
            let mut args = vec![];
            for ((a, b), ty) in call.spans.into_iter().zip(&types[1..]) {
                let arg = text.slice(a, b);
                let safe = match ty.as_str() {
                    "bool" => matches!(arg, "true" | "false"),
                    "int" => {
                        (1..=9).contains(&arg.len()) && arg.bytes().all(|b| b.is_ascii_digit())
                            || arg.strip_prefix("c_").is_some_and(|s| {
                                !s.is_empty()
                                    && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                            })
                    }
                    _ => false,
                };
                if !safe {
                    return Err(format!("non-constant event argument {}", call.name));
                }
                key.push('_');
                key.push_str(arg);
                args.push(arg)
            }
            if vars.insert(key.clone()) {
                fields.push((
                    types[0].clone(),
                    key.clone(),
                    format!("{}({})", call.name, args.join(",")),
                ))
            }
            edits.push((call.start, call.end, key))
        }
        let mut result = String::new();
        let mut start = 0;
        for (a, b, var) in edits {
            result.push_str(text.slice(start, a));
            result.push_str(&var);
            start = b
        }
        result.push_str(&source[text.byte(start)..]);
        Ok((result, fields))
    }
}

/// A Galaxy token offset counts Unicode scalars. Avoid a full index for
/// ASCII workers and avoid quadratic slicing of localized scripts.
pub(crate) struct ScalarText<'a>(&'a str, Vec<usize>);
impl<'a> ScalarText<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        let offsets = if source.is_ascii() {
            vec![]
        } else {
            source
                .char_indices()
                .map(|(i, _)| i)
                .chain([source.len()])
                .collect()
        };
        Self(source, offsets)
    }
    pub(crate) fn byte(&self, i: usize) -> usize {
        if self.1.is_empty() {
            i
        } else {
            self.1[i]
        }
    }
    pub(crate) fn slice(&self, a: usize, b: usize) -> &'a str {
        &self.0[self.byte(a)..self.byte(b)]
    }
}

pub fn direct_timer(source: &str, effects: &Effects) -> Result<bool, String> {
    if !source.contains("EventTimer") {
        return Ok(false);
    }
    let syntax = Syntax::parse(source)?;
    let mut last = None;
    let mut first = None;
    for (i, t) in syntax.items.iter().enumerate() {
        if t.text == "EventTimer" {
            last = Some(t.line)
        }
        if first.is_none()
            && (matches!(t.text, "while" | "for" | "do")
                || t.kind == Kind::Name
                    && syntax.items.get(i + 1).is_some_and(|s| s.text == "(")
                    && effects.suspends(&syntax, i))
        {
            first = Some(t.line);
        }
    }
    Ok(matches!((first,last),(Some(end),Some(read)) if read<end)
        && !effects.wait_calls(source)?.is_empty())
}

pub fn initialize(
    owner: u32,
    actions: &str,
    json: &str,
    timers: &HashSet<String>,
    regions: &HashSet<String>,
) -> Result<String, String> {
    let uses = tokens(actions)
        .map(|t| t.map(|t| t.text))
        .collect::<Result<HashSet<_>, _>>()
        .map_err(|e| e.to_string())?;
    let inputs: Inputs = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let mut lines = vec![];
    for (var, (kind, dims)) in inputs {
        if !uses.contains(var.as_str()) {
            continue;
        }
        let tracked = dims.is_empty()
            && ((kind == "timer" && timers.contains(&var))
                || (kind == "region" && regions.contains(&var)));
        if !tracked
            && ((!generic(&kind) && kind != "playergroup")
                || dims
                    .iter()
                    .any(|s| s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit())))
        {
            return Err("dynamic local initializer".into());
        }
        let keys = if dims.is_empty() {
            vec![String::new()]
        } else {
            indices(&format!("[{}]", dims.join("][")))?
        };
        for suffix in keys {
            let slot = if lines.is_empty() {
                owner.to_string()
            } else {
                format!("{owner}_{}", lines.len())
            };
            lines.push(
                PARTS["initialize"]
                    .replace("$slot", &slot)
                    .replace("$target", &format!("{var}{suffix}")),
            )
        }
    }
    Ok(lines.join("\n"))
}

/// Only accept direct, rank-matched assignments from generated entry cells.
/// Variable names inside comments and quoted literals never count as writes.
pub fn bridge(worker: &str, owner: u32) -> Result<(String, String), String> {
    let mut decl = String::new();
    let mut invoke = String::new();
    let prefix = format!("uwEntry{owner}");
    if worker.contains(&prefix) {
        let mut types = HashMap::new();
        let syntax = Syntax::parse(worker)?;
        for ts in syntax.items.chunk_by(|a, b| a.line == b.line) {
            if ts.len() < 3 || ts[0].kind != Kind::Name || ts.last().unwrap().text != ";" {
                continue;
            }
            let mut j = 1;
            while j + 2 < ts.len()
                && ts[j].text == "["
                && ts[j + 1].text.bytes().all(|c| c.is_ascii_digit())
                && ts[j + 2].text == "]"
            {
                j += 3
            }
            let rank = (j - 1) / 3;
            if j + 2 == ts.len() && ts[j].kind == Kind::Name {
                types.insert((ts[j].text, rank), ts[0].text);
                continue;
            }
            if j + 3 != ts.len() || ts[j].text != "=" {
                continue;
            }
            let entry = ts[j + 1].text;
            let Some(tail) = entry.strip_prefix(&prefix) else {
                continue;
            };
            if !tail.is_empty()
                && !tail
                    .strip_prefix('_')
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            {
                continue;
            }
            let kind = types
                .get(&(ts[0].text, rank))
                .copied()
                .ok_or("invalid prologue transfer")?;
            if !generic(kind) && !matches!(kind, "playergroup" | "timer" | "region") {
                return Err("invalid prologue transfer".into());
            }
            let target = ts[..j].iter().map(|t| t.text).collect::<String>();
            decl.push_str(
                &PARTS["declare"]
                    .replace("$type", kind)
                    .replace("$entry", entry),
            );
            decl.push('\n');
            invoke.push_str(
                &PARTS["assign"]
                    .replace("$entry", entry)
                    .replace("$target", &target),
            );
            invoke.push(' ');
        }
    }
    decl.push_str(worker);
    invoke.push_str(&PARTS["run"].replace("$owner", &owner.to_string()));
    Ok((decl, invoke))
}

pub type Prologue = (String, String, String, String, String);

pub fn flags(kind: &str, arguments: &str) -> Result<(String, String), String> {
    let ts = tokens(arguments)
        .map(|t| t.map(|t| t.text))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    match ts.as_slice() {
        ["bool", check, ",", "bool", run] if kind == "bool" => {
            Ok((check.to_string(), run.to_string()))
        }
        _ => Err("unexpected callback parameters".into()),
    }
}

/// Expand only markers in the original template. User strings may contain
/// words like "$run" and must never be treated as another template.
pub(crate) fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut parts = template.split('$');
    let mut out = String::from(parts.next().unwrap());
    for tail in parts {
        let (value, rest) = values
            .iter()
            .find_map(|(key, value)| tail.strip_prefix(key).map(|rest| (*value, rest)))
            .expect("missing entry marker");
        out.push_str(value);
        out.push_str(rest);
    }
    out
}

pub fn guard(raw: &str, check: String, run: String) -> Result<(String, Prologue), String> {
    let (decl, mut init, conditions, tail): (String, String, String, String) =
        serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let mut end = 0;
    let mut dynamic = false;
    for t in tokens(&init) {
        let t = t.map_err(|e| e.to_string())?;
        dynamic |= t.text == "(";
        end = t.end;
    }
    if !dynamic {
        return Err("no dynamic initializer".into());
    }
    init.truncate(ScalarText::new(&init).byte(end));
    let ts = tokens(&tail)
        .map(|t| t.map(|t| t.text))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    if !ts.ends_with(&["return", "true", ";"]) {
        return Err("custom return value".into());
    }
    if ts.iter().any(|s| *s == check || *s == run) {
        return Err("invocation flags inside actions".into());
    }
    let body = fill(
        PARTS["body"],
        &[("decl", &decl), ("init", &init), ("tail", &tail)],
    );
    Ok((body, (decl, init, conditions, check, run)))
}

pub fn dispatch(worker: &str, owner: u32, parts: Prologue) -> Result<String, String> {
    let (decl, init, conditions, check, run) = parts;
    let (mut text, invoke) = bridge(worker, owner)?;
    text.push('\n');
    text.push_str(&fill(
        PARTS["dispatch"],
        &[
            ("owner", &owner.to_string()),
            ("decl", &decl),
            ("init", &init),
            ("conditions", &conditions),
            ("check", &check),
            ("run", &run),
            ("invoke", &invoke),
        ],
    ));
    text.push('\n');
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_agreement_and_capture_order() {
        let catalog=Catalog::from_json(r#"{"EventPlayer":{"sdk":["int"],"editor97563":["int"]},"EventBad":{"sdk":["int"],"editor97563":["unit"]},"EventCutsceneId":{"sdk":["int"],"editor97563":["int"]}}"#).unwrap();
        let (out, fields) = catalog
            .capture(
                "Say(\"😀EventPlayer()\"); Send(EventPlayer(),EventPlayer());",
                false,
            )
            .unwrap();
        assert_eq!(
            out,
            "Say(\"😀EventPlayer()\"); Send(uwEventPlayer,uwEventPlayer);"
        );
        assert_eq!(fields.len(), 1);
        assert!(catalog.capture("EventBad();", false).is_err());
        assert!(catalog.capture("EventCutsceneId();", false).is_err());
    }
    #[test]
    fn user_literals_survive_dispatch() {
        let worker = "bool Test(){\n int[2] x;\n x[1]=uwEntry3;\n return true;\n}";
        let (decl, invoke) = bridge(worker, 3).unwrap();
        assert!(decl.starts_with("int uwEntry3;\n"));
        assert_eq!(invoke, "uwEntry3=x[1]; UMSW_Run3();");
        assert!(bridge(&worker.replace("x[1]", "x"), 3).is_err());
        let src = dispatch(
            worker,
            3,
            (
                "".into(),
                "Say(\"$run\");".into(),
                "".into(),
                "check".into(),
                "act".into(),
            ),
        )
        .unwrap();
        assert!(src.contains("Say(\"$run\");"));
    }
}
