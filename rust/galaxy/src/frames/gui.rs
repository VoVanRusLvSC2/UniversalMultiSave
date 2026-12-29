//! Match executable Galaxy statements to their editor nodes. The editor
//! document stays with the caller. Edits use original Unicode coordinates.
use super::{recursive::HelpersIndex, sections};
use crate::{
    calls::Syntax,
    effects::{Effects, Function, Range},
    inline, Kind, Token,
};
use crate::{source::ScalarText, templates::fill};
use std::collections::HashMap;
use std::sync::LazyLock;

static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("FrameGui")));
/// XML IDs assigned to calls generated for map triggers and action definitions.
/// Both the emitter and the packed-map reader must use the same namespace.
#[derive(Clone, Copy)]
pub enum Dispatch {
    Trigger,
    Action,
}

impl Dispatch {
    fn base(self) -> u32 {
        match self {
            Self::Trigger => 0xAB180000,
            Self::Action => 0xAB225000,
        }
    }

    pub fn id(self, owner: u32) -> String {
        format!("{:08X}", self.base() + owner)
    }

    pub fn owner(id: &str) -> Option<u32> {
        if id.len() != 8 {
            return None;
        }
        let value = u32::from_str_radix(id, 16).ok()?;
        [Self::Trigger, Self::Action].into_iter().find_map(|kind| {
            value
                .checked_sub(kind.base())
                .filter(|n| (1..=super::MAX_OWNERS).contains(n))
        })
    }
}

pub type Edit = (usize, usize, String);
pub type Action = (usize, String, usize, String, String, String, String, Range);

pub fn guarded(body: &str, expected: usize) -> Result<Vec<Edit>, String> {
    let syntax = Syntax::parse(body)?;
    let ts = &syntax.items;
    let source = ScalarText::new(body);
    let mut edits = vec![];
    for call in syntax.calls("Wait").filter(|c| c.name == "Wait") {
        let [duration, clock] = call.spans.as_slice() else {
            return Ok(vec![]);
        };
        let clock = source.slice(clock.0, clock.1);
        let Some(end) = ts.get(call.after).filter(|t| t.text == ";") else {
            return Ok(vec![]);
        };
        // A guard inserts a conditional. Reject single-line control bodies
        // where that conditional could change which if owns an else.
        if (call.index > 0 && !matches!(ts[call.index - 1].text, "{" | "}" | ";" | ":"))
            || !matches!(clock, "c_timeGame" | "c_timeReal")
            || ts[call.index..call.after].iter().any(|t| {
                t.kind == Kind::String
                    || t.text.starts_with("auto")
                    || matches!(t.text, "{" | "}" | ";")
            })
        {
            return Ok(vec![]);
        }
        let value = source.slice(duration.0, duration.1);
        edits.push((
            call.start,
            end.end,
            fill(PARTS["guard"], &[("duration", value), ("clock", clock)]),
        ));
    }
    if edits.len() != expected {
        edits.clear();
    }
    Ok(edits)
}

/// Every extra worker has a resume callback. Only a genuine delayed startup
/// may run outside a restore, even when a helper has zero arguments.
pub fn extra(
    owner: u32,
    name: &str,
    args: Option<&str>,
    sites: usize,
    worker: &str,
) -> (Vec<String>, String, Vec<String>) {
    let id = owner.to_string();
    let mut install = vec![PARTS["install"].replace("$owner", &id)];
    if args.is_none() {
        install.push(PARTS["startup"].replace("$owner", &id));
    }
    let callback = fill(
        PARTS["callback"],
        &[
            ("owner", &id),
            ("name", name),
            ("args", args.unwrap_or_default()),
        ],
    );
    let joins = worker.matches("UMSW_Call(uwSlot,").count();
    let mut report = vec![];
    if joins > 0 {
        report.push(format!(
            "ChildContinuation\t{joins}\t{name} (requires one managed child)"
        ));
    }
    let kind = if args.is_some() {
        "HelperWait"
    } else {
        "LibraryInitWait"
    };
    report.push(format!("{kind}\t{}\t{name}", sites as i64 - joins as i64));
    (install, callback, report)
}

fn matches(ts: &[Token<'_>], pattern: &[&str]) -> bool {
    ts.len() == pattern.len() && ts.iter().zip(pattern).all(|(t, s)| t.text == *s)
}

fn delayed(f: &Function, ts: &[Token<'_>], name: &str) -> Option<(Range, String)> {
    if f.kind != "bool"
        || f.calls.iter().filter(|(n, _)| n == "Wait").count() != 1
        || f.calls
            .iter()
            .any(|(n, _)| n.starts_with("Event") || n == "TriggerGetCurrent")
    {
        return None;
    }
    let signature = &ts[ts.partition_point(|t| t.start < f.arguments.0)
        ..ts.partition_point(|t| t.start < f.arguments.1)];
    if !matches(signature, &["bool", "testConds", ",", "bool", "runActions"]) {
        return None;
    }
    let begin = ts.partition_point(|t| t.start < f.body.0);
    let end = ts.partition_point(|t| t.start < f.body.1);
    let gate = [
        "if",
        "(",
        "!",
        "runActions",
        ")",
        "{",
        "return",
        "true",
        ";",
        "}",
    ];
    let at = ts[begin..end]
        .windows(gate.len())
        .position(|w| matches(w, &gate))?;
    let wait = ts[begin + at + gate.len()..end].get(..7)?;
    if !matches(&wait[..2], &["Wait", "("])
        || wait[2].kind != Kind::Number
        || !matches(&wait[3..], &[",", "c_timeGame", ")", ";"])
    {
        return None;
    }
    let statement = format!("Wait({}, c_timeGame);", wait[2].text);
    Some((
        (wait[0].start, wait[6].end),
        fill(PARTS["delay"], &[("name", name), ("wait", &statement)]),
    ))
}

pub type Delay = (String, Range, Range, String);
pub type Library = Vec<Option<Delay>>;

/// The trigger must be private to the initialization path. A reference in
/// any other expression can invoke it before or after its original delay.
pub fn libraries(source: &str, prefixes: &[String]) -> Result<Vec<Library>, String> {
    let syntax = Syntax::parse(source)?;
    let ts = &syntax.items;
    let functions = Effects::catalog().fragments(&syntax)?;
    let mut callbacks = HashMap::new();
    for f in &functions {
        if let Some(name) = f.name.strip_suffix("_Func") {
            callbacks.insert(name, f);
        }
    }
    let text = ScalarText::new(source);
    let mut counts = HashMap::new();
    let mut starts = HashMap::new();
    for (i, t) in ts.iter().enumerate() {
        if t.kind == Kind::Name && t.text.starts_with("lib") {
            *counts.entry(t.text).or_insert(0usize) += 1;
        }
        if t.text != "TriggerAddEventMapInit"
            || (i > 0 && !matches!(ts[i - 1].text, ";" | "{" | "}"))
        {
            continue;
        }
        if let Some([open, arg, close, semi]) = ts.get(i + 1..i + 5) {
            if open.text == "(" && close.text == ")" && semi.text == ";" {
                let original = &source[..text.byte(t.start)];
                let indent = original.len() - original.trim_end_matches([' ', '\t']).len();
                starts.insert(arg.text, (t.start - indent, semi.end));
            }
        }
    }
    let mut result = vec![];
    for prefix in prefixes {
        let mut rows = vec![];
        for triple in ts
            .windows(3)
            .filter(|w| w[0].text == "trigger" && w[1].text.starts_with(prefix) && w[2].text == ";")
        {
            let name = triple[1].text;
            let plan = (|| {
                if counts.get(name) != Some(&3) {
                    return None;
                }
                let f = callbacks.get(name)?;
                let start = *starts.get(name)?;
                let (wait, entry) = delayed(f, ts, name)?;
                Some((name.into(), start, wait, entry))
            })();
            rows.push(plan);
        }
        result.push(rows);
    }
    Ok(result)
}

fn initial(ty: &str) -> Option<&'static str> {
    match ty {
        "int" | "byte" => Some("0"),
        "bool" => Some("false"),
        "fixed" => Some("0.0"),
        "string" => Some("\"\""),
        "point" | "unit" | "unitgroup" | "playergroup" => Some("null"),
        _ => None,
    }
}

/// Standalone actions are paired with the editor only when every definition
/// lines up. An additional caller makes the action an inline candidate instead.
pub fn actions(
    source: &str,
    nodes: &[(usize, usize)],
    helpers: &HelpersIndex,
) -> Result<Vec<Action>, String> {
    let syntax = Syntax::parse(source)?;
    let ts = &syntax.items;
    let functions = Effects::catalog().fragments(&syntax)?;
    let actions: Vec<_> = functions
        .iter()
        .filter(|f| f.name.starts_with("gf_"))
        .collect();
    if actions.len() != nodes.len() {
        return Ok(vec![]);
    }
    let mut counts = HashMap::new();
    let mut prototypes = HashMap::new();
    for call in syntax.calls("gf_") {
        *counts.entry(call.name).or_insert(0usize) += 1;
        if call.index > 0
            && ts[call.index - 1].text == "void"
            && ts.get(call.after).is_some_and(|t| t.text == ";")
        {
            prototypes.insert(call.name, call.start);
        }
    }
    let text = ScalarText::new(source);
    let defs = helpers.definitions(false);
    let mut plans = vec![];
    for (index, (f, &(params, waits))) in actions.into_iter().zip(nodes).enumerate() {
        let name = f.name.as_str();
        if waits == 0
            || f.kind != "void"
            || !defs.contains_key(name)
            || counts.get(name) != Some(&2)
            || prototypes.get(name).is_none_or(|&pos| pos >= f.start)
            || f.calls.iter().any(|(n, _)| {
                n.starts_with("gf_")
                    || n.starts_with("Event")
                    || matches!(n.as_str(), "TriggerExecute" | "TriggerGetCurrent")
            })
            || f.calls.iter().filter(|(n, _)| n == "Wait").count() != waits
        {
            continue;
        }
        let specs = crate::calls::arguments(text.slice(f.arguments.0, f.arguments.1))?;
        let Some(fields) = specs
            .iter()
            .map(|spec| {
                let (ty, var) = inline::parameter(spec)?;
                if !var.starts_with("lp_") {
                    return None;
                }
                Some((ty, var, initial(ty)?))
            })
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        if fields.len() != params {
            continue;
        }
        let aliases: Vec<_> = (0..params).map(|i| format!("uwArg{i}")).collect();
        let signature = fields
            .iter()
            .zip(&aliases)
            .map(|((ty, _, _), arg)| format!("{ty} {arg}"))
            .collect::<Vec<_>>()
            .join(",");
        let args = fields
            .iter()
            .map(|field| field.1)
            .collect::<Vec<_>>()
            .join(",");
        let defaults = fields
            .iter()
            .map(|field| field.2)
            .collect::<Vec<_>>()
            .join(",");
        let entry = fill(
            PARTS["invoke"],
            &[("name", name), ("args", &aliases.join(","))],
        );
        let Ok((flat, _)) = inline::expand(&entry, defs, |_, _, _, _| Ok(None)) else {
            continue;
        };
        plans.push((
            index,
            name.into(),
            f.start,
            flat,
            signature,
            args,
            defaults,
            f.body,
        ));
    }
    Ok(plans)
}

pub fn bind_action(
    owner: u32,
    worker: &str,
    signature: &str,
    args: &str,
) -> (String, String, String) {
    let before = format!("bool UMSW_Run{owner}()");
    let after = format!("bool UMSW_Run{owner}({signature})");
    let id = owner.to_string();
    let declaration = fill(
        PARTS["forward"],
        &[("owner", &id), ("signature", signature)],
    );
    let call = fill(PARTS["call"], &[("owner", &id), ("args", args)]);
    (worker.replace(&before, &after), declaration, call)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inline::{Helpers, Names};
    #[test]
    fn guard_is_all_or_nothing() {
        let body = "// Wait(1,c_timeGame);\n Wait(Next(3,4),c_timeReal);";
        let edits = guarded(body, 1).unwrap();
        assert_eq!(
            edits[0].2,
            "if (!UMSW_Guard(Next(3,4), c_timeReal)) { return true; }"
        );
        assert!(guarded(body, 2).unwrap().is_empty());
        for body in [
            "Wait(auto1,c_timeGame);",
            "if (x) Wait(4,c_timeGame);",
            "Wait(4,c_timeAI);",
        ] {
            assert!(guarded(body, 1).unwrap().is_empty());
        }
    }
    #[test]
    fn startup_needs_one_private_reference_path() {
        let code = r#"// 🕒
trigger libX_gt_A;
bool libX_gt_A_Func(bool testConds,bool runActions){
 if (!runActions) {return true;}
 Wait(2.0,c_timeGame); Reward(); return true;
}
void Init(){
 libX_gt_A=TriggerCreate("libX_gt_A_Func");
 TriggerAddEventMapInit(libX_gt_A);
}"#;
        let prefixes = ["libX_gt_".into()];
        let plans = libraries(code, &prefixes).unwrap();
        let (name, start, wait, entry) = plans[0][0].as_ref().unwrap();
        assert_eq!(name, "libX_gt_A");
        let text = ScalarText::new(code);
        assert_eq!(
            text.slice(start.0, start.1),
            " TriggerAddEventMapInit(libX_gt_A);"
        );
        assert_eq!(text.slice(wait.0, wait.1), "Wait(2.0,c_timeGame);");
        assert!(entry.contains("TriggerExecute(libX_gt_A,false,true)"));
        for changed in [
            code.replace("Reward();", "Reward(EventPlayer());"),
            code.replace("Reward();", "TriggerEnable(libX_gt_A,false);"),
        ] {
            assert!(libraries(&changed, &prefixes).unwrap()[0][0].is_none());
        }
    }
    #[test]
    fn uncalled_actions_are_resume_only() {
        let body = "Wait(lp_delay,c_timeGame);";
        let code = format!("void gf_A(fixed lp_delay); void gf_A(fixed lp_delay){{{body}}}");
        let defs = Helpers::from([(
            "gf_A".into(),
            ("void".into(), "fixed lp_delay".into(), body.into()),
        )]);
        let index = HelpersIndex::new(defs, Names::new(), Helpers::new());
        let plans = actions(&code, &[(1, 1)], &index).unwrap();
        assert_eq!(plans[0].4, "fixed uwArg0");
        assert_eq!(plans[0].6, "0.0");
        assert!(
            actions(&(code + "void Start(){gf_A(1.0);}"), &[(1, 1)], &index)
                .unwrap()
                .is_empty()
        );
        assert_eq!(extra(2, "gf_A", Some(""), 1, "").0.len(), 1);
        assert_eq!(extra(2, "libX_gt_A", None, 1, "").0.len(), 2);
    }
}
