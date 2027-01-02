//! Verify click subscriptions and the exact targets in each continuation.
use super::{
    calls::{endpoints, lex, locate},
    workers::count,
    CHECK, PREP, SAVE,
};
use crate::keys::binding_key;
use std::collections::{HashMap, HashSet};
type Check<T> = Result<T, String>;

// Derive the obligation from the window graph. Removing the guard and
// its evidence together must not make a supported choice pass the audit.
fn required_owner(rows: &[String], target: &str) -> Check<Option<String>> {
    let (path, index) = match target.strip_suffix(']').and_then(|s| s.rsplit_once('[')) {
        Some((base, slot)) => (format!("{base}[i0]"), Some(slot)),
        None => (target.to_owned(), None),
    };
    let edge = format!("WindowEdge49\tControl\t{path}\t");
    let mut edges = rows.iter().filter_map(|s| s.strip_prefix(&edge));
    let Some(value) = edges.next() else {
        return Ok(None);
    };
    let (parent, actual) = value.split_once('\t').ok_or("Malformed choice window")?;
    if edges.next().is_some() || parent != actual {
        return Err(format!("Ambiguous choice window {target}"));
    }
    let supported = format!("Supported\tDialog\t{parent}\t");
    if rows.iter().any(|s| s.starts_with(&supported)) {
        return Ok(None);
    }
    let live = format!("LiveOwnerCheck\tControl\t{path}\t{parent}");
    let root = format!("WindowRoot49\tDialog\t{parent}\t");
    if !rows.contains(&live) || !rows.iter().any(|s| s.starts_with(&root)) {
        return Err(format!("Unverified choice window {target}"));
    }
    Ok(Some(match index {
        Some(slot) => parent.replace("[i0]", &format!("[{slot}]")),
        None => parent.to_owned(),
    }))
}

pub fn check(words: &[&str], rows: &[String]) -> Check<()> {
    verify(words, &endpoints(words)?, rows)
}

pub(super) fn verify(words: &[&str], ends: &[usize], rows: &[String]) -> Check<()> {
    let mut owners = HashMap::new();
    for row in rows
        .iter()
        .filter_map(|s| s.strip_prefix("ChoiceOwner52\t"))
    {
        let parts = row.split('\t').collect::<Vec<_>>();
        let [field, button, parent] = parts.as_slice() else {
            return Err("Invalid click owner evidence".into());
        };
        if owners.insert((*field, *button), *parent).is_some() {
            return Err(format!("Duplicate click owner {button}"));
        }
    }
    let entries: Vec<_> = rows
        .iter()
        .filter_map(|row| row.strip_prefix("DelayedClick49\t"))
        .collect();
    if entries.is_empty()
        && owners.is_empty()
        && !words.iter().any(|w| w.starts_with("UMSF49_ChoiceA"))
    {
        return Ok(());
    }
    let mut functions = HashMap::new();
    for (i, w) in words.windows(3).enumerate() {
        if !matches!(w[0], "void" | "bool" | "int") || w[2] != "(" {
            continue;
        }
        let start = ends[i + 2] + 1;
        if words.get(start) == Some(&"{")
            && functions
                .insert(w[1], &words[start..=ends[start]])
                .is_some()
        {
            return Err(format!("Duplicate event function {}", w[1]));
        }
    }
    let mut pending: HashSet<_> = functions
        .keys()
        .copied()
        .filter(|n| n.starts_with("UMSF49_ChoiceA"))
        .collect();
    for row in entries {
        let fields: Vec<_> = row.split('\t').collect();
        let &[role, field, handle, writer, reader, local, targets] = fields.as_slice() else {
            return Err("Invalid delayed click row".into());
        };
        let id = binding_key(field, role);
        let choice = format!("UMSF49_Choice{id}");
        let matcher = format!("UMSF49_Matches{id}");
        if role != "Control"
            || !pending.remove(choice.as_str())
            || !functions.contains_key(matcher.as_str())
        {
            return Err(format!("Unproven delayed click {field}"));
        }
        for (name, expr) in [
            (
                SAVE,
                format!(r#"UMS_SaveInt("{id}",1+{matcher}({field}));"#),
            ),
            (CHECK, format!("if(!{choice}(true))")),
            (PREP, format!("if(!{choice}(false))")),
            (&choice, format!("{field}=value;")),
        ] {
            let Some(&body) = functions.get(name) else {
                return Err(format!("Missing {name} for {field}"));
            };
            if count(body, &expr)? != 1
                || name == PREP
                    && !matches!((locate(body,"UMSX_EndLayout();")?,locate(body,&expr)?),(Some(a),Some(b)) if a<b)
            {
                return Err(format!("Invalid event choice in {name} for {field}"));
            }
        }
        let hits = |expr: &str| -> Check<usize> {
            let tokens = lex(expr)?;
            Ok(functions
                .values()
                .map(|body| body.windows(tokens.len()).filter(|w| *w == tokens).count())
                .sum())
        };
        let args = format!(
            "({handle},c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick)"
        );
        let wrapped = hits(&format!("{TRACKED}{args}"))?;
        if wrapped > 0 {
            verify_wrapper(words)?;
        }
        if wrapped + hits(&format!("TriggerAddEventDialogControl{args}"))? != 1
            || hits(&format!(r#"{handle}=TriggerCreate("{writer}")"#))? != 1
            || hits(&format!("{field}=EventDialogControl();"))? != 1
        {
            return Err(format!("Unverified click subscription for {field}"));
        }
        // A consumer lifted out of its reader still needs exactly one load
        // followed by every comparison in the same continuation.
        let load = format!("{local}={field};");
        let mut consumer = None;
        for (&name, &body) in &functions {
            if name != reader && !name.starts_with("UMSW_Run") && !name.starts_with("UMSX_Action") {
                continue;
            }
            if let Some(i) = locate(body, &load)? {
                if consumer.is_some() || count(body, &load)? != 1 {
                    return Err(format!("Ambiguous event consumer for {field}"));
                }
                consumer = Some(&body[i + lex(&load)?.len()..]);
            }
        }
        let body = consumer.ok_or_else(|| format!("Missing event consumer for {field}"))?;
        let mut seen = HashSet::new();
        for (i, target) in targets.split(',').enumerate() {
            if i >= 30
                || target.is_empty()
                || !seen.insert(target)
                || count(body, &format!("{local}=={target})"))? != 1
            {
                return Err(format!("Missing or invalid event branch {target}"));
            }
            let bit = 1u32 << i;
            let owner = owners.remove(&(field, target));
            let supported = format!("Supported\tControl\t{field}\t");
            if rows.iter().any(|s| s.starts_with(&supported))
                && owner != required_owner(rows, target)?.as_deref()
            {
                return Err(format!("Missing or changed click owner {target}"));
            }
            if let Some(parent) = owner {
                let guard = crate::transfer::clicks::owner_guard(&id, target, parent);
                let prep = functions[PREP];
                if count(prep, &guard)? != 1
                    || !matches!((locate(prep,"UMSX_EndLayout();")?,locate(prep,&guard)?,locate(prep,&format!("if(!{choice}(false))"))?),
                         (Some(layout),Some(at),Some(bind)) if layout<at && at<bind)
                {
                    return Err(format!("Missing or misplaced click owner check {target}"));
                }
            }
            if count(
                functions[matcher.as_str()],
                &format!("if(value=={target}){{bits+={bit};}}"),
            )? != 1
                || count(
                    functions[choice.as_str()],
                    &format!("if((bits&{bit})!=0){{value={target};}}"),
                )? != 1
            {
                return Err(format!("Changed event target {target}"));
            }
        }
    }
    if !pending.is_empty() || !owners.is_empty() {
        return Err("Missing delayed event evidence".into());
    }
    Ok(())
}
// An embedded mod rewrites wildcard subscriptions before packaging.
const TRACKED: &str = "UMSX_TriggerAddEventDialogControl";
const SUBSCRIPTIONS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../src/mod/tracked/Subscriptions.galaxy"
));

fn verify_wrapper(words: &[&str]) -> Check<()> {
    let source = lex(SUBSCRIPTIONS)?;
    let start = source
        .windows(3)
        .position(|w| w == ["void", TRACKED, "("])
        .ok_or("Missing tracked subscription template")?;
    let ends = endpoints(&source)?;
    let open = ends[start + 2] + 1;
    let expected = &source[start..=ends[open]];
    if words
        .windows(expected.len())
        .filter(|w| *w == expected)
        .count()
        != 1
    {
        return Err("Missing or modified dialog subscription wrapper".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incomplete_window_requires_the_actual_projected_click_parent() {
        let mut rows = vec![
            "WindowEdge49\tControl\tbutton[i0]\tmenu[i0]\tmenu[i0]".to_string(),
            "LiveOwnerCheck\tControl\tbutton[i0]\tmenu[i0]".to_string(),
            "WindowRoot49\tDialog\tmenu[i0]\t1".to_string(),
        ];
        assert_eq!(
            required_owner(&rows, "button[3]").unwrap().as_deref(),
            Some("menu[3]")
        );
        assert_eq!(required_owner(&rows, "other[3]").unwrap(), None);
        rows.pop();
        assert!(required_owner(&rows, "button[3]").is_err());
        rows.push("Supported\tDialog\tmenu[i0]\tAll transfers".to_string());
        assert_eq!(required_owner(&rows, "button[3]").unwrap(), None);
    }

    #[test]
    fn only_a_real_forwarding_call_can_witness_a_tracked_subscription() {
        verify_wrapper(&lex(SUBSCRIPTIONS).unwrap()).unwrap();
        for change in [
            SUBSCRIPTIONS.replace(
                "handler,seat,control,eventType",
                "handler,0,control,eventType",
            ),
            SUBSCRIPTIONS.replace("UMSX_RecordPlayerEvent(handler,seat);", ""),
            format!("{SUBSCRIPTIONS}\n{SUBSCRIPTIONS}"),
        ] {
            assert!(verify_wrapper(&lex(&change).unwrap()).is_err())
        }
    }
}
