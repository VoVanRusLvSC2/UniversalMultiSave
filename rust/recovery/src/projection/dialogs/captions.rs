//! A conditional constructor becomes one publication only after the linker
//! has checked every include. Preserve the branch-local claims on failure.
use super::{rows, Failure, Syntax, Value};
use serde_json::json;

type Caption = (String, String, usize, String, bool);
type Candidate = (Caption, Vec<usize>, Vec<String>, Value, usize);

fn append(w: &mut Value, key: &str, row: Value) -> Result<(), Failure> {
    w[key]
        .as_array_mut()
        .ok_or_else(|| Failure::InvalidPlan(format!("Missing caption evidence: {key}")))?
        .push(row);
    Ok(())
}

pub(super) fn join(w: &mut Value, syntax: &mut Syntax, others: &[String]) -> Result<(), Failure> {
    let Some(candidates) = w.get("branchCaptions") else {
        return Ok(());
    };
    let candidates: Vec<Candidate> = serde_json::from_value(candidates.clone())
        .map_err(|e| Failure::InvalidPlan(format!("Invalid branch captions: {e}")))?;
    for (recipe, ends, symbols, effects, origin) in candidates {
        let (owner, field, pos, ..) = &recipe;
        if ends.len() < 2
            || !syntax.globals.contains(field)
            || !syntax.globals.contains(owner)
            || syntax.invalid.contains(field)
            || syntax.invalid.contains(owner)
            || !syntax
                .getters
                .get(pos)
                .is_some_and(|s| s == "DialogControlLastCreated")
            || syntax.owners.iter().any(|r| r.0 == *field)
            || !syntax
                .factories
                .iter()
                .filter(|r| r.0 == *field)
                .map(|r| r.1)
                .eq(ends)
            || !syntax.axes.iter().any(|r| r.0 == *field && r.2 == *pos)
            || symbols
                .iter()
                .any(|s| others.iter().any(|text| text.contains(s)))
            || effects[0] != field.as_str()
            || rows(w, "controlEffects")?
                .iter()
                .any(|r| r[0] == field.as_str())
        {
            continue;
        }
        // The assignment following the join reads the actual engine cursor.
        // Keep its original offset and do not replay a branch condition.
        let site = syntax.owners.len();
        syntax.factories.retain(|r| r.0 != *field);
        syntax
            .registrations
            .push((field.clone(), "Control".into(), *pos));
        syntax
            .owners
            .push((field.clone(), "Control".into(), owner.clone()));
        append(w, "registrations", json!([field, "Control", pos]))?;
        append(w, "widgetOwners", json!([field, "Control", owner]))?;
        append(
            w,
            "flowControls",
            json!([[site, "c_triggerControlTypeLabel", null, origin], symbols]),
        )?;
        append(w, "controlEffects", effects)?;
        append(w, "captionChildren", json!(recipe))?;
    }
    Ok(())
}
