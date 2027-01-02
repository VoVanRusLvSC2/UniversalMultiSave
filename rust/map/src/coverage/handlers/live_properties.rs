//! Join constructor, listener and layout evidence before enabling a codec.
//! Relative controls can be restored only after all of their anchors exist.
use super::{
    dialog_bindings::{click_routes, effects, locations},
    dialog_families::{invalid, text, Inputs},
    live_ui, Failure,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::{
    layout,
    transfer::{
        clicks::Clicks,
        projection::{self, Graph, Sites},
        registry::{cursor::External, layout::declaration},
        Names,
    },
};

fn rows<'a>(w: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> {
    w[k].as_array().into_iter().flatten()
}

fn sites(input: &Inputs<'_>) -> Result<Sites, Failure> {
    let w = &input.projection["widgets"];
    let flow = live_ui::flow(w)?;
    let (_, rejected) = flow
        .classify(&External::Symbols(input.imports.clone()))
        .map_err(Failure::InvalidPlan)?;
    let mut facts = Sites {
        owners: flow.sites.into_iter().map(|r| r.0).collect(),
        named: locations(w, "namedAnchors")?,
        relative: locations(w, "relativeControls")?,
        checked: rows(w, "checkedListeners")
            .map(text)
            .collect::<Result<_, _>>()?,
        ..Default::default()
    };
    for r in rows(w, "controlEffects") {
        if !rejected.contains(&text(&r[0])?) {
            facts.effects.push(effects(r)?);
        }
    }
    for r in rows(w, "selectionEffects") {
        facts.selections.push((
            serde_json::from_value(r[0].clone()).map_err(invalid)?,
            effects(&r[1])?,
        ));
    }
    Ok(facts)
}

fn anchors(g: &mut Graph, s: &Sites) {
    let paths: HashMap<_, _> = g
        .edges
        .iter()
        .map(|(p, _, _)| (declaration(p), p))
        .collect();
    let windows = g
        .edges
        .iter()
        .map(|(p, _, expr)| (p.clone(), expr.clone()))
        .collect::<Vec<_>>();
    let links = s
        .relative
        .iter()
        .filter_map(|(i, host)| {
            let child = *paths.get(s.owners.get(*i)?)?;
            Some((child.clone(), paths.get(host).copied().cloned()))
        })
        .collect::<Vec<_>>();
    g.anchors = layout::anchors(&windows, &links)
        .into_iter()
        .map(|(child, parents)| (child, parents.into_iter().collect()))
        .collect();
}

// Only admit reverse-ordered sibling layouts for a complete AST allocation
// run. A second writer, unrelated sibling or failed member retires the run.
type LayoutRun = (String, Vec<String>);

fn groups(w: &Value, g: &Graph, s: &Sites) -> Result<Vec<LayoutRun>, Failure> {
    let mut counts = HashMap::new();
    for row in rows(w, "widgetOwners").filter(|r| r[1] == "Control") {
        *counts.entry(text(&row[0])?).or_insert(0usize) += 1;
    }
    let mut origins = HashMap::new();
    for row in rows(w, "rawControls") {
        if let (Some(i), Some(pos)) = (row[0].as_u64(), row[3].as_u64()) {
            if let Some(path) = s.owners.get(i as usize) {
                origins.insert(path, pos);
            }
        }
    }
    let lists = |key| {
        rows(w, key)
            .map(|r| {
                Ok((
                    text(&r[0])?,
                    serde_json::from_value::<Vec<String>>(r[1].clone()).map_err(invalid)?,
                ))
            })
            .collect::<Result<HashMap<_, _>, Failure>>()
    };
    let hosts = lists("placementHosts")?;
    let runs = lists("layoutRuns")?;
    let edges: HashMap<_, _> = g
        .edges
        .iter()
        .map(|(p, owner, expr)| (p, (owner, expr)))
        .collect();
    let single = |p: &String| {
        !p.contains('[')
            && edges.contains_key(p)
            && origins.contains_key(p)
            && counts.get(p) == Some(&1)
            && !g.displaced.contains(p)
            && !g.anchors.contains_key(p)
            && !g.includes.contains(p.split('.').next().unwrap_or(p))
    };
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for (item, parents) in &hosts {
        let [host] = parents.as_slice() else { continue };
        if single(item)
            && single(host)
            && !hosts.contains_key(host)
            && edges[item] == edges[host]
            && origins[item] < origins[host]
        {
            groups.entry(host.clone()).or_default().push(item.clone());
        }
    }
    groups.retain(|host, items| {
        items.sort_by_key(|item| origins[item]);
        runs.get(host) == Some(items)
            && items
                .windows(2)
                .all(|pair| origins[&pair[0]] != origins[&pair[1]])
    });
    // Hosts can be synthetic names. Their spelling carries no information
    // about the stacking order in the constructor.
    let mut ordered: Vec<_> = groups.into_iter().collect();
    ordered.sort_by_key(|(host, _)| origins[host]);
    Ok(ordered)
}

fn evaluate(s: &Sites, g: &Graph, report: &[String]) -> Result<projection::Patch, Failure> {
    projection::plan_fields(
        s,
        g,
        report,
        g.edges.iter().enumerate().map(|(i, r)| (i, r.0.as_str())),
    )
    .map_err(Failure::InvalidPlan)
}

pub(super) fn compile(
    input: &Inputs<'_>,
    live: &Value,
    selected: &Value,
    delayed: &Clicks,
) -> Result<Value, Failure> {
    let mut g = Graph {
        includes: input.imports.clone(),
        panels: input.panels.clone(),
        delayed: delayed.clone().into_iter().collect(),
        ..Default::default()
    };
    let mut parents = HashMap::new();
    for r in rows(live, "links") {
        if let Some(kind) = r[3].as_str() {
            let name = text(&r[0])?;
            parents.insert(name.clone(), text(&r[1])?);
            g.native.insert(name, kind.into());
        }
    }
    let mut projected = Names::new();
    for row in rows(live, "report") {
        let mut cols = row.as_str().unwrap_or_default().split('\t');
        let (Some(tag), Some("Control"), Some(p)) = (cols.next(), cols.next(), cols.next()) else {
            continue;
        };
        match tag {
            "Displaced48" => {
                g.displaced.insert(p.into());
            }
            "ProjectedChild48" | "SplitChild48" => {
                projected.insert(p.into());
            }
            _ => {}
        }
    }
    for r in rows(selected, "edges") {
        let p = text(&r[0])?;
        projected.insert(p.clone());
        if let Some(n) = r[3].as_u64() {
            g.capacities.insert(p.clone(), n as usize);
        }
        g.edges.push((p.clone(), text(&r[1])?, parents[&p].clone()));
    }
    for r in rows(live, "fixed") {
        let p = text(&r[0])?;
        if !g.displaced.contains(&p)
            && g.native
                .get(&p)
                .is_some_and(|k| k == "c_triggerControlTypeProgressBar")
        {
            g.fixed
                .insert(p, serde_json::from_value(r[1].clone()).map_err(invalid)?);
        }
    }
    for (alias, (_, owner, _)) in &input.selections.bindings {
        if g.native.contains_key(owner) && !g.displaced.contains(owner) {
            g.aliases.push((alias.clone(), owner.clone()));
        }
    }
    let mut report = click_routes(
        input,
        &g.native.keys().cloned().collect(),
        &projected,
        false,
    )?;
    let s = sites(input)?;
    let fixed: Vec<(String, String)> =
        serde_json::from_value(input.triggers["fixed"].clone()).map_err(invalid)?;
    report.extend(ums_galaxy::clicks::helpers::collect(
        input.source,
        &s,
        &g,
        &fixed.into_iter().collect(),
        &report,
    ));
    anchors(&mut g, &s);
    let mut families = groups(&input.projection["widgets"], &g, &s)?;
    if !families.is_empty() {
        for (host, items) in &families {
            for p in items {
                g.anchors.insert(p.clone(), Names::from([host.clone()]));
            }
        }
        let trial = evaluate(&s, &g, &report)?;
        families.retain(|(host, items)| {
            let complete =
                trial.profiles.contains(host) && items.iter().all(|p| trial.profiles.contains(p));
            if !complete {
                for p in items {
                    g.anchors.remove(p);
                }
            }
            complete
        });
    }
    let patch = evaluate(&s, &g, &report)?;
    let steps = transfers(input, selected, &g, &patch, &families)?;
    report.extend(patch.append);
    report.sort();
    for (host, items) in families {
        if !patch.profiles.contains(&host) || items.iter().any(|p| !patch.profiles.contains(p)) {
            return Err(Failure::InvalidPlan(format!(
                "Incomplete sibling group {host}"
            )));
        }
        report.push(format!(
            "LayoutGroup50\tControl\t{host}\t{}",
            items.join(",")
        ));
    }
    let mut profiles = patch.profiles.into_iter().collect::<Vec<_>>();
    profiles.sort();
    Ok(
        json!({"approvals":patch.replace.into_iter().map(|(_,r)|r).collect::<Vec<_>>(),"steps":steps,"report":report,"profiles":profiles,"samples":patch.samples,"panels":patch.panels,"named":patch.named,"meters":g.fixed}),
    )
}

use ums_galaxy::transfer::{
    owners::{self, Owner},
    surface::{Control, Position},
};

/// Inspection and publication must use the same parent expression, key axes,
/// and property guards. A typed edge alone does not certify a full profile.
pub(super) fn binding(
    path: &str,
    parent: &str,
    expr: &str,
    indices: &[String],
    g: &Graph,
    patch: &projection::Patch,
    host: Option<String>,
) -> Result<(Owner, Control), String> {
    let kind = &g.native[path];
    let named = patch.named.get(path);
    let sample = patch.samples.get(path).copied();
    let meter = g.fixed.get(path).copied();
    let displaced = g.displaced.contains(path);
    let owner = Owner {
        parent: expr.to_owned(),
        kind: Some(kind.clone()),
        profile: patch.profiles.contains(path),
        displaced,
        edge: Some(owners::indexed(parent, "Dialog", indices)),
        sample: sample.map(|mask| mask as usize),
        meter,
        panel: patch.panels.get(path).cloned(),
        named: named
            .map(|(p, n)| owners::grid_key(p).map(|key| (key, *n)))
            .transpose()?,
        ..Default::default()
    };
    let control = Control {
        position: Some(Position {
            owner: expr.to_owned(),
            native: kind.clone(),
            profile: patch.profiles.contains(path),
            displaced,
            named: named.map(|(p, n)| (p.clone(), n.to_string())),
            host,
            panel: owner.panel.clone(),
            sample: sample.map(|n| n.to_string()),
            fixed: meter.map(|n| n.to_string()),
            ..Default::default()
        }),
        ..Default::default()
    };
    Ok((owner, control))
}

/// Generate probes using the same projected bank key for every owner check.
/// A slot can be vacant in the checkpoint even when the current UI is full.
fn transfers(
    input: &Inputs<'_>,
    selected: &Value,
    g: &Graph,
    patch: &projection::Patch,
    families: &[LayoutRun],
) -> Result<Vec<Value>, Failure> {
    use ums_galaxy::transfer::{Phase, Plan};
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let fields = input
        .controls
        .iter()
        .map(|f| (&f.path, &f.axes))
        .collect::<HashMap<_, _>>();
    let hosts = families
        .iter()
        .flat_map(|(host, items)| items.iter().map(move |child| (child, host)))
        .collect::<HashMap<_, _>>();
    let mut steps = vec![];
    for (edge, (path, parent, expr)) in rows(selected, "edges").zip(&g.edges) {
        if !patch.profiles.contains(path) {
            continue;
        }
        let axes = fields
            .get(path)
            .ok_or_else(|| Failure::InvalidPlan(format!("Missing projected control {path}")))?;
        let indices: Vec<String> = serde_json::from_value(edge[2].clone()).map_err(invalid)?;
        let (owner, control) = binding(
            path,
            parent,
            expr,
            &indices,
            g,
            patch,
            hosts.get(path).copied().cloned(),
        )
        .map_err(Failure::InvalidPlan)?;
        let row = plan
            .row(path, "Control", (*axes).clone(), Phase::Save)
            .map_err(Failure::InvalidPlan)?;
        let capture = control
            .capture(&plan, &row, &row.key_line)
            .map_err(Failure::InvalidPlan)?;
        let save = super::live_ui::transfer_loop(&row, &owner.guard(&row, &capture.code))?;
        let checks = owner
            .preflight(&row, &row.key_line)
            .map_err(Failure::InvalidPlan)?;
        steps.push(json!([
            path,
            save,
            checks.join("\n"),
            capture.readback.join("\n"),
            capture.checks.join("\n")
        ]));
    }
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn family() -> (Graph, Sites, Value) {
        let s = Sites {
            owners: vec!["a".into(), "b".into(), "caption".into()],
            ..Default::default()
        };
        let g = Graph {
            edges: s
                .owners
                .iter()
                .map(|name| (name.clone(), "panel".into(), "panel".into()))
                .collect(),
            ..Default::default()
        };
        let facts = json!({
            "widgetOwners":[["a","Control"],["b","Control"],["caption","Control"]],
            "placementHosts":[["a",["caption"]],["b",["caption"]]],
            "rawControls":[[0,"","",100],[1,"","",200],[2,"","",300]],
            "layoutRuns":[["caption",["a","b"]]]
        });
        (g, s, facts)
    }
    #[test]
    fn layout_runs_follow_constructor_offsets_instead_of_symbol_order() {
        let (mut g, mut sites, mut facts) = family();
        for (index, name) in ["x", "y", "z"].into_iter().enumerate() {
            sites.owners.push(name.into());
            g.edges.push((name.into(), "panel".into(), "panel".into()));
            facts["widgetOwners"]
                .as_array_mut()
                .unwrap()
                .push(json!([name, "Control"]));
            facts["rawControls"].as_array_mut().unwrap().push(json!([
                index + 3,
                "",
                "",
                10 + index
            ]));
        }
        facts["placementHosts"]
            .as_array_mut()
            .unwrap()
            .extend([json!(["y", ["z"]]), json!(["x", ["z"]])]);
        facts["layoutRuns"]
            .as_array_mut()
            .unwrap()
            .push(json!(["z", ["x", "y"]]));
        let data = groups(&facts, &g, &sites).unwrap();
        assert_eq!(data[0].0, "z");
        assert_eq!(data[0].1, ["x", "y"]);
        assert_eq!(data[1].0, "caption");
    }

    #[test]
    fn reverse_placement_requires_an_exact_run_and_unique_writers() {
        let (g, s, mut facts) = family();
        let data = groups(&facts, &g, &s).unwrap();
        assert_eq!(data[0].0, "caption");
        assert_eq!(data[0].1, ["a", "b"]);
        facts["rawControls"][0][3] = json!(250);
        assert!(groups(&facts, &g, &s).unwrap().is_empty());
        facts["rawControls"][0][3] = json!(100);
        facts["widgetOwners"]
            .as_array_mut()
            .unwrap()
            .push(json!(["a", "Control"]));
        assert!(groups(&facts, &g, &s).unwrap().is_empty());
    }
    #[test]
    fn losing_one_sibling_or_moving_it_outside_the_window_retires_the_group() {
        let (mut g, s, facts) = family();
        g.displaced.insert("b".into());
        assert!(groups(&facts, &g, &s).unwrap().is_empty());
        g.displaced.clear();
        g.edges[1].2 = "another".into();
        assert!(groups(&facts, &g, &s).unwrap().is_empty());
    }
}
