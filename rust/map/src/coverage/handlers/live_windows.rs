//! Build replay-only windows from verified UI constructors. Never invoke
//! the original startup callback or the profile actions bound to checkboxes.
use super::{
    dialog_families::{invalid, text, Inputs},
    Failure,
};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::transfer::{
    linked::Graph,
    live_owners::children::Origins,
    panels::{Private, Windows},
    Names, Routes,
};

type Constructors = Vec<(String, String, bool)>;
fn decode<T: serde_core::de::DeserializeOwned>(v: &Value) -> Result<T, Failure> {
    serde_json::from_value(v.clone()).map_err(invalid)
}
fn rows<'a>(tree: &'a Value, name: &str) -> impl Iterator<Item = &'a Value> {
    tree[name].as_array().into_iter().flatten()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn compile(
    w: &Value,
    graph: &Graph,
    kinds: &Routes,
    builders: &Routes,
    starts: &Origins,
    fields: &[(String, String, String)],
    input: &Inputs<'_>,
    notes: &mut Vec<String>,
) -> Result<Constructors, Failure> {
    let mut plans = Windows {
        owners: graph.owners.clone(),
        known: kinds.keys().cloned().collect(),
        eligible: fields
            .iter()
            .filter(|r| r.2 == "Dialog")
            .map(|r| r.0.clone())
            .collect(),
        occupied: builders.keys().cloned().collect(),
        external: input.imports.clone(),
        offsets: starts.clone(),
    };
    for row in rows(w, "linkedOrigins") {
        let id: usize = decode(&row[0])?;
        let (name, _) = graph
            .sites
            .get(id)
            .ok_or_else(|| Failure::InvalidPlan("Missing linked control origin".into()))?;
        plans
            .offsets
            .entry(name.clone())
            .or_default()
            .push(decode(&row[1])?);
    }
    let mut windows = vec![];
    for row in rows(w, "startupWindows") {
        windows.push(Private {
            owner: text(&row["owner"])?,
            helper: text(&row["helper"])?,
            chain: decode(&row["chain"])?,
            recipe: text(&row["recipe"])?,
            image: decode(&row["image"])?,
            origins: decode(&row["origins"])?,
        });
    }
    let mut eligible: Names = plans
        .eligible
        .difference(&plans.occupied)
        .cloned()
        .collect();
    let changes = plans.bind(windows, notes);
    notes.extend(changes.notes);
    let mut out = changes.windows;
    for (path, ..) in &out {
        eligible.remove(path);
    }
    if !kinds.values().any(|k| k == "c_triggerControlTypeCheckBox") {
        return Ok(out);
    }
    let fixed: Routes = decode::<Vec<(String, String)>>(&input.triggers["fixed"])?
        .into_iter()
        .collect();
    for spec in rows(w, "stockForms") {
        let owner = text(&spec["owner"])?;
        if !eligible.contains(&owner)
            || rows(w, "registrations")
                .filter(|r| r[0] == owner && r[1] == "Dialog")
                .count()
                != 1
        {
            continue;
        }
        if let Some((recipe, report)) =
            form(spec, &owner, &graph.owners, kinds, &fixed, input.imports)?
        {
            eligible.remove(&owner);
            notes.extend(report);
            out.push((owner, recipe, false));
        }
    }
    Ok(out)
}

fn form(
    spec: &Value,
    owner: &str,
    owners: &Routes,
    kinds: &Routes,
    fixed: &Routes,
    external: &Names,
) -> Result<Option<(String, Vec<String>)>, Failure> {
    let children: Vec<(String, Vec<String>, Option<String>)> = decode(&spec["children"])?;
    let members: Vec<_> = children.iter().filter_map(|r| r.2.clone()).collect();
    let expected: Names = owners
        .iter()
        .filter(|(_, p)| p.as_str() == owner)
        .map(|(p, _)| p.clone())
        .collect();
    if members.len() != expected.len()
        || members.iter().cloned().collect::<Names>() != expected
        || !external.is_disjoint(&expected)
        || [
            owner,
            "DialogControlLastCreated",
            "DialogLastCreated",
            "EventDialogControl",
            "DialogControlGetDialog",
            "DialogDestroy",
            "DialogDestroyAll",
            "DialogControlDestroy",
            "DialogControlDestroyAll",
        ]
        .iter()
        .any(|n| external.contains(*n))
    {
        return Ok(None);
    }
    let args: Vec<String> = decode(&spec["args"])?;
    let mut body = vec![
        format!("DialogCreate({});", args.join(",")),
        format!("{owner}=DialogLastCreated();"),
    ];
    for (maker, args, field) in &children {
        let Some(suffix) = maker.strip_prefix("libNtve_gf_CreateDialogItem") else {
            return Ok(None);
        };
        if !matches!(suffix, "Button" | "CheckBox" | "Label") {
            return Ok(None);
        }
        let assign = if let Some(name) = field {
            if kinds.get(name) != Some(&format!("c_triggerControlType{suffix}")) {
                return Ok(None);
            }
            format!("{name}=")
        } else {
            String::new()
        };
        let args = std::iter::once(owner)
            .chain(args.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(",");
        body.push(format!("{assign}UMSX_{maker}({args});"));
    }
    let mut counts = HashMap::new();
    for t in decode::<Vec<String>>(&spec["listeners"])? {
        *counts.entry(t).or_insert(0usize) += 1;
    }
    let mut listeners = HashMap::new();
    for (t, n) in counts {
        if n != 1 {
            continue;
        }
        if let Some(f) = fixed.get(&t) {
            if listeners.insert(f, t).is_some() {
                return Ok(None);
            }
        }
    }
    let mut notes = vec![];
    for check in rows(spec, "checks") {
        let name = text(&check[0])?;
        let mut events = BTreeMap::new();
        for f in decode::<Vec<String>>(&check[1]["events"])? {
            *events.entry(f).or_insert(0usize) += 1;
        }
        if !expected.contains(&name)
            || !decode::<Names>(&check[1]["helpers"])?.is_disjoint(external)
            || !events.keys().all(|f| listeners.contains_key(f))
        {
            continue;
        }
        for (f, n) in events {
            notes.push(format!(
                "CheckedRoute49\tControl\t{name}\t{}\t{f}\t{name}\t{n}",
                listeners[&f]
            ));
        }
    }
    if notes.is_empty() {
        return Ok(None);
    }
    notes.push(format!(
        "StockForm49\tDialog\t{owner}\t{}\t{}",
        children.len(),
        members.join(",")
    ));
    for name in members {
        notes.push(format!("SplitChild48\tControl\t{name}\t{owner}"));
    }
    Ok(Some((body.join("\n"), notes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn replays_visual_order_without_profile_or_click_handlers() {
        let mut spec = json!({
            "args":["120","40","c_anchorCenter","0","0","false"],
            "children":[["libNtve_gf_CreateDialogItemLabel",["12"],null],["libNtve_gf_CreateDialogItemCheckBox",["32"],"toggle"]],
            "listeners":["change"],
            "checks":[["toggle",{"events":["onChange","onChange"],"helpers":["writeProfile"]}]]
        });
        let owners = Routes::from([("toggle".into(), "menu".into())]);
        let kinds = Routes::from([("toggle".into(), "c_triggerControlTypeCheckBox".into())]);
        let listeners = Routes::from([("change".into(), "onChange".into())]);
        let build = |data: &Value, external: Names| {
            form(data, "menu", &owners, &kinds, &listeners, &external).unwrap()
        };
        let (body, notes) = build(&spec, Names::new()).unwrap();
        assert!(body.find("ItemLabel").unwrap() < body.find("toggle=UMSX_").unwrap());
        assert!(!body.contains("writeProfile") && !body.contains("onChange"));
        assert!(notes.iter().any(|s| s.ends_with("onChange\ttoggle\t2")));
        for symbol in ["writeProfile", "toggle", "DialogControlDestroy"] {
            assert!(build(&spec, Names::from([symbol.into()])).is_none());
        }
        spec["listeners"] = json!(["change", "change"]);
        assert!(build(&spec, Names::new()).is_none());
        spec["listeners"] = json!(["change"]);
        spec["children"][1][0] = json!("libNtve_gf_CreateDialogItemButton");
        assert!(build(&spec, Names::new()).is_none());
    }
}
