//! The trigger registry owns callback identity. A worker can use a separate
//! execution host and can dispatch to other public handles, including nullable
//! aliases. Check both ends of those edges while the frame is still parked.
//! This is deliberately separate from proof of the callee's UI and effects.
use super::inject_fields;
use crate::{gui::assembly::ResultSet, library::bindings::Aliases};
use std::collections::{BTreeMap, BTreeSet};
use ums_galaxy::{calls::Syntax, source::ScalarText, transfer::events::Events, Kind};
use ums_recovery::Failure;

/// Index definitions once, even when a provider exports many callbacks.
/// A prototype, comment or ambiguous definition cannot establish ownership.
fn definitions<'a>(
    script: &'a str,
    owners: &[(String, u32)],
) -> Result<BTreeMap<u32, &'a str>, String> {
    let source = ScalarText::new(script);
    let mut result = BTreeMap::new();
    let mut pending = owners
        .iter()
        .map(|(_, id)| (format!("UMSW_Run{id}"), *id))
        .collect::<BTreeMap<_, _>>();
    let mut head = Vec::new();
    let mut depth = 0usize;
    let mut active = None;
    for t in ums_galaxy::tokens(script) {
        let t = t.map_err(|e| e.to_string())?;
        if depth == 0 {
            match t.text {
                "{" => {
                    if let ["bool", name, "(", ")"] = head.as_slice() {
                        if let Some(id) = pending.get(*name) {
                            active = Some((*id, t.end));
                        }
                    }
                    head.clear();
                }
                ";" => head.clear(),
                _ if head.len() < 5 => head.push(t.text),
                _ => {}
            }
        }
        match t.text {
            "{" => depth += 1,
            "}" => {
                depth = depth.checked_sub(1).ok_or("Unexpected worker terminator")?;
                if depth == 0 {
                    if let Some((id, start)) = active.take() {
                        if result.insert(id, source.slice(start, t.start)).is_some() {
                            pending.remove(&format!("UMSW_Run{id}"));
                            result.remove(&id);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err("Unclosed worker".into());
    }
    Ok(result)
}

/// Check every direct use, including enable tests nested inside a condition.
/// Reject computed operands, local shadowing, synchronous calls, and worker
/// copies which no longer park on this exact owner and site set.
fn targets(body: &str, id: u32, sites: u32, adopted: bool) -> Option<BTreeSet<&str>> {
    let syntax = Syntax::parse(body).ok()?;
    let owner = id.to_string();
    let mut steps = BTreeSet::new();
    let mut claims = 0;
    let mut seen = BTreeMap::<&str, usize>::new();
    for call in syntax.calls("") {
        let name = call.name.strip_prefix("UMSX_").unwrap_or(call.name);
        if !matches!(name, "UMSW_Park" | "UMSW_Claim")
            && !name.starts_with("Trigger")
            && name != "libNtve_gf_TriggerExecuteByName"
        {
            continue;
        }
        let args = syntax.items[call.index + 2..call.after - 1]
            .iter()
            .map(|t| t.text)
            .collect::<Vec<_>>();
        let target = match (name, args.as_slice()) {
            ("UMSW_Claim", [host]) if *host == owner => {
                claims += 1;
                continue;
            }
            ("UMSW_Park", [host, ",", step, ",", "uwDelay", ",", "uwMap", "[", slot, "]"])
                if *host == owner && *slot == owner =>
            {
                let step = step.parse::<u32>().ok()?;
                if !(1..=sites).contains(&step) || !steps.insert(step) {
                    return None;
                }
                continue;
            }
            ("TriggerIsEnabled" | "TriggerStop", [h])
            | ("TriggerEnable", [h, ",", "true" | "false"])
            | ("TriggerExecute", [h, ",", "true" | "false", ",", "false"]) => *h,
            ("TriggerEnable", ["TriggerGetCurrent", "(", ")", ",", "true" | "false"])
                if adopted =>
            {
                continue
            }
            ("TriggerGetCurrent", [])
                if adopted
                    && call.index >= 2
                    && syntax.items[call.index - 2].text == "TriggerEnable" =>
            {
                continue
            }
            _ => return None,
        };
        if syntax.items[call.index + 2].kind != Kind::Name {
            return None;
        }
        *seen.entry(target).or_default() += 1;
    }
    if claims != 1 || sites == 0 || steps.len() != sites as usize {
        return None;
    }
    for token in &syntax.items {
        if let Some(n) = seen.get_mut(token.text) {
            *n = n.checked_sub(1)?;
        }
    }
    Some(seen.into_keys().collect())
}

fn identifier(s: &str) -> bool {
    let mut items = ums_galaxy::tokens(s);
    matches!(items.next(), Some(Ok(t)) if t.kind==Kind::Name && t.text==s) && items.next().is_none()
}

/// Never interpolate a path expression or an identifier shadowed by a local
/// of UMSW_Fields. Conditional startup registrations have no unconditional
/// callback identity, even when the path appears in the fixed set.
fn global(s: &str) -> bool {
    identifier(s) && !matches!(s, "i" | "key" | "save" | "k" | "mask" | "p")
}

struct Registry<'a> {
    events: &'a Events,
    aliases: &'a Aliases,
    owners: &'a [(String, u32)],
}
impl Registry<'_> {
    fn fixed(&self, name: &str) -> Option<&str> {
        let cb = self.events.fixed.get(name)?;
        (global(name)
            && identifier(cb)
            && !self.events.modes.contains_key(name)
            && !self.aliases.contains_key(name)
            && !self.events.ticks.contains(name))
        .then_some(cb.as_str())
    }
    // A second trigger can have the identical callback name. An adopted
    // target must still be the instance installed in its worker slot, even
    // when the target itself currently has no parked invocation.
    fn mismatch(&self, target: &str, callback: &str) -> Option<String> {
        let mut wrong = format!(r#"TriggerGetFunction({target})!="{callback}""#);
        if let Some(number) = callback.strip_prefix("UMSW_LibraryEntry") {
            let id = number.parse::<u32>().ok()?;
            if id == 0
                || number != id.to_string()
                || !self.owners.iter().any(|(h, n)| h == target && *n == id)
            {
                return None;
            }
            wrong.push_str(&format!(" || {target}!=uwMap[{id}]"));
        }
        Some(wrong)
    }

    fn changed(&self, h: &str) -> Option<String> {
        if let Some(callback) = self.fixed(h) {
            let wrong = self.mismatch(h, callback)?;
            return Some(format!("{h}==null || {wrong}"));
        }
        let choices = self.aliases.get(h)?;
        if !global(h) || choices.is_empty() || self.events.fixed.contains_key(h) {
            return None;
        }
        let mut wrong = Vec::new();
        for other in choices {
            let callback = self.fixed(other)?;
            let mismatch = self.mismatch(other, callback)?;
            wrong.push(format!("({h}!={other} || {mismatch})"));
        }
        Some(format!("{h}!=null && {}", wrong.join(" && ")))
    }
}

pub(crate) fn guard_dispatch(
    runtime: &mut ResultSet,
    events: &Events,
    aliases: &Aliases,
) -> Result<(), Failure> {
    if runtime.owners.is_empty() {
        return Ok(());
    }
    let registry = Registry {
        events,
        aliases,
        owners: &runtime.owners,
    };
    let bodies =
        definitions(&runtime.frames.script, &runtime.owners).map_err(Failure::InvalidPlan)?;
    let mut refresh = String::new();
    let mut notes = Vec::new();
    for (name, id) in &runtime.owners {
        let mut rows = runtime
            .frames
            .workers
            .iter()
            .filter(|(owner, _, _)| owner == id);
        let Some((_, host, sites)) = rows.next() else {
            continue;
        };
        if *id == 0
            || rows.next().is_some()
            || host != &format!("uwMap[{id}]")
            || runtime
                .owners
                .iter()
                .filter(|(h, n)| h == name || n == id)
                .count()
                != 1
        {
            continue;
        }
        let Some(body) = bodies.get(id) else { continue };
        let Some(callback) = registry.fixed(name) else {
            continue;
        };
        let entry = format!("UMSW_LibraryEntry{id}");
        let adopted = callback == entry;
        let Some(edges) = targets(body, *id, *sites, adopted) else {
            continue;
        };
        if edges.is_empty() {
            continue;
        }
        let Some(mut changed) = edges
            .iter()
            .map(|h| registry.changed(h))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        if !adopted {
            // The public eventless handle retains its original function. It
            // must never be confused with the private execution host.
            changed.push(format!(
                r#"{name}==null || {name}=={host} || TriggerGetFunction({name})!="{callback}""#
            ));
        } else {
            changed.push(format!("{name}!={host}"));
        }
        changed.push(format!(
            r#"{host}==null || uwTrigger[i]!={host} || TriggerGetFunction({host})!="{entry}""#
        ));
        refresh.push_str(
            &include_str!("../../../../../src/ums_scenario/galaxy/LibraryDispatch.galaxy")
                .replace("\r\n", "\n")
                .replace("@owner", &id.to_string())
                .replace("@source", name)
                .replace("@changed", &changed.join(") || (")),
        );
        notes.push(format!("LibraryDispatchWitness\ttrigger\t{name}\towner {id}, active host and direct callback identities checked at capture and restore: {}",edges.into_iter().collect::<Vec<_>>().join(", ")));
    }
    inject_fields(&mut runtime.frames.script, &refresh)?;
    runtime.frames.notes.extend(notes);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::runtime::Published;

    const BODY: &str = r#"
        // TriggerExecute(skipped,true,false);
        uwSlot=UMSW_Claim(2);
        uwSlot=UMSW_Park(2,1,uwDelay,uwMap[2]);
        if (TriggerIsEnabled(next)) {
            UMSX_TriggerStop(other);
            TriggerExecute(next,true,false);
        }
    "#;

    #[test]
    fn direct_references_must_account_for_every_dispatch_and_park() {
        let edges = targets(BODY, 2, 1, false).unwrap();
        assert_eq!(edges, BTreeSet::from(["next", "other"]));
        for unsafe_body in [
            BODY.replace("next,true,false", "next,true,true"),
            BODY.replace("other", "table[0]"),
            BODY.replace("next,true,false", "choose(),true,false"),
            BODY.replace("uwMap[2]", "uwMap[3]"),
            BODY.replace("UMSW_Claim(2)", "UMSW_Claim(1)"),
            format!("trigger next; {BODY}"),
            format!("{BODY} target=other;"),
            format!("{BODY} TriggerExecuteByName(name,true,false);"),
            format!("{BODY} uwSlot=UMSW_Park(2,1,uwDelay,uwMap[2]);"),
        ] {
            assert!(
                targets(&unsafe_body, 2, 1, false).is_none(),
                "{unsafe_body}"
            );
        }
        let current = format!("{BODY} TriggerEnable(TriggerGetCurrent(),false);");
        assert!(targets(&current, 2, 1, false).is_none());
        assert_eq!(targets(&current, 2, 1, true), Some(edges));
        assert!(targets(BODY, 2, 2, false).is_none());
    }

    fn runtime() -> ResultSet {
        let template = include_str!("../../../../../src/ums_scenario/galaxy/FrameTransfers.galaxy")
            .replace("\r\n", "\n");
        let fields = template
            .split_once("// @fields\n")
            .unwrap()
            .1
            .split_once("// @cursor\n")
            .unwrap()
            .0;
        ResultSet{
            owners:vec![("clock".into(),2)],
            frames:Published{
                workers:vec![(2,"uwMap[2]".into(),1)],
                script:format!("{fields}}}\n// 🌐 bool UMSW_Run2() {{}}\nbool UMSW_Run2();\nbool UMSW_Run2(){{{BODY}}}"),
                sites:Default::default(),notes:vec![],screen:None
            },
        }
    }

    #[test]
    fn nullable_dispatch_checks_all_choices_without_requiring_presence() {
        let mut events = Events::default();
        for (h, cb) in [
            ("clock", "Start"),
            ("other", "Stop"),
            ("a", "One"),
            ("b", "Two"),
        ] {
            events.fixed.insert(h.into(), cb.into());
        }
        let aliases = Aliases::from([("next".into(), BTreeSet::from(["a".into(), "b".into()]))]);
        let mut good = runtime();
        guard_dispatch(&mut good, &events, &aliases).unwrap();
        assert_eq!(good.frames.notes.len(), 1);
        for expected in [
            "uwOwner[i]==2",
            "clock==uwMap[2]",
            r#"TriggerGetFunction(clock)!="Start""#,
            r#"TriggerGetFunction(uwMap[2])!="UMSW_LibraryEntry2""#,
            r#"next!=null && (next!=a || TriggerGetFunction(a)!="One") && (next!=b || TriggerGetFunction(b)!="Two")"#,
            r#"TriggerGetFunction(other)!="Stop""#,
            "UMS.Block",
            "UMS.VerifyError",
            "uwOwner[i]=0",
        ] {
            assert!(good.frames.script.contains(expected), "{expected}");
        }
        Syntax::parse(&good.frames.script).unwrap();
        let mut duplicate = runtime();
        duplicate.frames.script.push_str("\nbool UMSW_Run2(){}");
        let mut wrong_slot = runtime();
        wrong_slot.frames.workers[0].1 = "uwMap[3]".into();
        for mut invalid in [duplicate, wrong_slot] {
            guard_dispatch(&mut invalid, &events, &aliases).unwrap();
            assert!(invalid.frames.notes.is_empty());
        }
        events
            .fixed
            .insert("other".into(), "UMSW_LibraryEntry9".into());
        let mut adopted = runtime();
        guard_dispatch(&mut adopted, &events, &aliases).unwrap();
        assert!(adopted.frames.notes.is_empty());
        adopted.owners.push(("other".into(), 9));
        guard_dispatch(&mut adopted, &events, &aliases).unwrap();
        assert!(adopted.frames.script.contains("other!=uwMap[9]"));
        events.fixed.insert("other".into(), "Stop".into());
        for conditional in [true, false] {
            if conditional {
                events.modes.insert("a".into(), "ready".into());
            } else {
                events.modes.clear();
                events.fixed.remove("b");
            }
            let mut blocked = runtime();
            guard_dispatch(&mut blocked, &events, &aliases).unwrap();
            assert!(blocked.frames.notes.is_empty());
            assert!(!blocked.frames.script.contains("External dispatch"));
        }
    }
}
