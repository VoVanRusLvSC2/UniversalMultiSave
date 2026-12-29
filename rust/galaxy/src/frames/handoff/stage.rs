//! Project saved slots into a constructor. Preflight every array index
//! before retiring any live UI, including a known fixed cell within bounds.
use super::{Handoff, PARTS};
use crate::{
    calls::Syntax,
    frames::registrations::patch,
    source::ScalarText,
    templates::{fill, render},
    tokens, Kind,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
pub type Index = (String, String, Option<String>);
pub type Case = (usize, bool, String, Vec<String>, Vec<Index>);
pub type Plans = BTreeMap<usize, Vec<Case>>;

pub fn cases(
    items: &[(usize, Handoff)],
    fields: &HashMap<String, String>,
    fixed: &HashMap<String, String>,
) -> Result<Vec<Case>, String> {
    let mut cases = vec![];
    for (pc, (child, ctor, captured, bounds)) in items {
        if captured.iter().any(|name| !fields.contains_key(name))
            || bounds.iter().any(|(name, _)| !captured.contains(name))
        {
            return Err("Missing constructor operand in wait frame".into());
        }
        let slot = |name: &str| format!("{}[i]", fields[name]);
        let mut edits = vec![];
        for tok in tokens(ctor) {
            let t = tok.map_err(|e| e.to_string())?;
            if t.kind == Kind::Name && captured.contains(t.text) {
                edits.push((t.start, t.end, slot(t.text)))
            }
        }
        let ctor = patch(ctor, edits)?;
        let mut guards = vec![];
        let mut indices = vec![];
        let mut seeds = BTreeSet::new();
        for (name, size) in bounds {
            let cell = slot(name);
            guards.push(format!("{cell}<0 || {cell}>={size}"));
            if let Some(value) = fixed.get(name) {
                seeds.insert((name, value));
            }
            indices.push((fields[name].clone(), size.clone(), fixed.get(name).cloned()));
        }
        for (var, value) in seeds {
            guards.push(format!("{}!={value}", slot(var)))
        }
        if *child {
            let syntax = Syntax::parse(&ctor)?;
            let (start, end) = syntax
                .calls("")
                .next()
                .and_then(|c| c.spans.first().copied())
                .ok_or("Missing staged control parent")?;
            guards.push(format!("{}<=0", ScalarText::new(&ctor).slice(start, end)));
        }
        cases.push((*pc, *child, ctor, guards, indices));
    }
    cases.sort_by_key(|r| r.0);
    Ok(cases)
}

pub fn checks(plans: &Plans, owners: &BTreeSet<usize>) -> Result<Vec<String>, String> {
    let mut out = vec![];
    for owner in owners {
        let Some(cases) = plans.get(owner) else {
            continue;
        };
        for (step, _, _, _, indices) in cases {
            for (slot, limit, exact) in indices {
                let key = slot.strip_prefix("uwData").unwrap_or(slot);
                if !key
                    .strip_prefix("int")
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
                {
                    return Err(format!("Expected integer frame index, got {slot}"));
                }
                out.push(render(
                    galaxy!("CheckHandoffIndex"),
                    &[
                        ("owner", &owner.to_string()),
                        ("step", &step.to_string()),
                        ("slot", key),
                        ("limit", limit),
                        ("expected", exact.as_deref().unwrap_or("-1")),
                    ],
                ));
            }
        }
    }
    Ok(out)
}

pub fn emit(plans: &Plans, workers: &BTreeMap<usize, String>) -> Result<String, String> {
    let mut functions = vec![];
    let mut routes = vec![];
    for (owner, worker) in workers {
        if !worker.contains("uwHandoffNew") {
            continue;
        }
        let script = Syntax::parse(worker)?;
        let sites = script
            .items
            .windows(6)
            .filter(|w| {
                w.iter()
                    .map(|t| t.text)
                    .eq(["uwHandoffNew", "=", "uwHandoff", "[", "uwSlot", "]"])
            })
            .count();
        if sites == 0 {
            continue;
        }
        let entries = plans.get(owner).map(Vec::as_slice).unwrap_or_default();
        if sites != entries.len()
            || entries.iter().map(|c| c.0).collect::<BTreeSet<_>>().len() != sites
        {
            return Err(format!(
                "Missing or ambiguous UI replay plan for worker {owner}"
            ));
        }
        let mut cases = Vec::new();
        for (pc, child, ctor, guards, _) in entries {
            let check = if guards.is_empty() {
                "false".to_owned()
            } else {
                guards.join(" || ")
            };
            cases.push(render(
                galaxy!("StageHandoffCase"),
                &[
                    ("pc", &pc.to_string()),
                    ("child", &child.to_string()),
                    ("invalid", &check),
                    ("create", ctor),
                ],
            ));
        }
        let id = owner.to_string();
        functions.push(render(
            galaxy!("StageHandoffOwner"),
            &[("owner", &id), ("cases", &cases.join("\n"))],
        ));
        routes.push(fill(PARTS["route"], &[("owner", &id)]));
    }
    if routes.is_empty() {
        return Ok(String::new());
    }
    functions.push(render(
        galaxy!("StageHandoff"),
        &[("routes", &routes.join("\n"))],
    ));
    Ok(functions.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_seed_keeps_sibling_cells_isolated() {
        let items = vec![(
            2,
            (
                true,
                "Make(panel[cell],\"cell\", cell)".into(),
                ["cell".into()].into(),
                vec![("cell".into(), "9".into())],
            ),
        )];
        let fields = HashMap::from([("cell".into(), "uwDataint2".into())]);
        let fixed = HashMap::from([("cell".into(), "3".into())]);
        let cases = cases(&items, &fields, &fixed).unwrap();
        assert_eq!(
            cases[0].2,
            "Make(panel[uwDataint2[i]],\"cell\", uwDataint2[i])"
        );
        assert_eq!(
            cases[0].3,
            [
                "uwDataint2[i]<0 || uwDataint2[i]>=9",
                "uwDataint2[i]!=3",
                "panel[uwDataint2[i]]<=0"
            ]
        );
        let plans = Plans::from([(1, cases)]);
        let checks = checks(&plans, &[1].into()).unwrap();
        assert!(checks[0].contains("destination!=3"));
        let src =
            "void W(){uwHandoffNew = uwHandoff[uwSlot]; /* uwHandoffNew=uwHandoff[uwSlot] */}";
        let workers = BTreeMap::from([(1, src.into())]);
        assert!(emit(&plans, &workers).unwrap().contains("UMSW_StageUI1"));
        assert!(emit(&Plans::new(), &workers).is_err());
    }
}
