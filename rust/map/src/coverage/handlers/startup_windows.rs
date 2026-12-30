//! Resolve windows only after their child and listener plans have closed.
//! Keep the actual constructor body so a bounded roster can be checked
//! against the same source that produces the replay helper.
use super::{
    dialog_bindings,
    dialog_families::{invalid, text, Inputs as Family},
    Analysis, Failure,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::{
    inventory::{dialog_projection, policy::Field},
    transfer::{
        startup::{self, Effects, Evidence, Graph},
        startup_rosters,
        surface::Dialog,
        window_slots, Fields, Names, Phase, Plan,
    },
};

fn rows<'a>(w: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> {
    w[k].as_array().into_iter().flatten()
}
fn present(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Null => false,
        Value::Array(a) => !a.is_empty(),
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_i64() != Some(0),
        Value::Object(o) => !o.is_empty(),
    }
}
macro_rules! decode {
    ($v:expr) => {
        serde_json::from_value($v.clone()).map_err(invalid)?
    };
}

fn evidence(input: &Family<'_>) -> Result<Option<Evidence>, Failure> {
    let w = &input.projection["widgets"];
    if ["all", "unknownRetirement", "opaqueRetirement"]
        .iter()
        .any(|k| present(&w[*k]))
        || rows(w, "widgetRetirements").any(|r| r[0] == "?" && r[1] == "DialogDestroy")
    {
        return Ok(None);
    }
    let mut facts = Evidence::default();
    if rows(w, "fixedWindows").next().is_none() && rows(w, "atomicWindows").next().is_none() {
        return Ok(None);
    }
    facts.owners = decode!(w["widgetOwners"]);
    facts.unknown = decode!(w["invalidWrites"]);
    facts.unknown.extend(
        rows(w, "destroyed")
            .map(text)
            .collect::<Result<Vec<_>, _>>()?,
    );
    facts.closed = rows(w, "closedNamed").map(text).collect::<Result<_, _>>()?;
    if rows(w, "fixedHides").next().is_some()
        && ["UMSL47_HideDialog", "DialogSetVisible", "PlayerGroupAll"]
            .iter()
            .all(|n| !input.imports.contains(*n))
    {
        let mut spans = vec![];
        for r in rows(input.projection, "functions").filter(|r| r[2] == "UMSL47_HideDialog") {
            spans.push((decode!(r[0]), decode!(r[1])));
        }
        if dialog_projection::retained(input.source, &spans) {
            facts.retained = decode!(w["fixedHides"]);
        }
    }
    for r in rows(w, "fixedWindows") {
        facts
            .sources
            .push((text(&r[0])?, decode!(r[1]), text(&r[2])?));
    }
    for r in rows(w, "windowEffects") {
        let name = text(&r[0])?;
        let e = Effects {
            count: decode!(r[1]),
            writes: decode!(r[2]),
            children: present(&r[3]),
            escapes: decode!(r[4]),
        };
        // Ambiguous summaries must fail the single-constructor check.
        if facts.effects.insert(name.clone(), e).is_some() {
            facts.effects.insert(name, Effects::default());
        }
    }
    for r in rows(w, "fixedBorrows") {
        let borrowed: Names = decode!(r[2]);
        facts
            .borrowed
            .entry(text(&r[0])?)
            .or_default()
            .extend(borrowed);
    }
    for r in rows(w, "unboundChildren") {
        facts.unbound.insert(text(&r[0])?);
    }
    for r in rows(w, "eagerChildren") {
        facts.eager.push((text(&r[0])?, decode!(r[1])));
    }
    for r in rows(w, "projectedRosters") {
        facts
            .projected
            .push((text(&r[0])?, decode!(r[1]), decode!(r[2])));
    }
    for r in rows(w, "boundedRosters") {
        facts
            .bounded
            .push((text(&r[0])?, decode!(r[1]), decode!(r[2])));
    }
    for r in rows(w, "atomicWindows") {
        facts.families.push(startup::Family {
            parent: text(&r[0])?,
            route: decode!(r[1]),
            members: decode!(r[2]),
            sites: if r.get(3).is_some() {
                decode!(r[3])
            } else {
                Default::default()
            },
            elapsed: r[4] == "elapsed",
        });
    }
    Ok(Some(facts))
}

pub(super) struct Inputs<'a> {
    pub fields: &'a [Field],
    pub live: &'a Value,
    pub builders: Vec<(String, String)>,
    pub private: &'a Names,
    pub built: HashMap<String, startup::Triple>,
    pub notes: &'a [String],
    pub approvals: Vec<String>,
}

impl Inputs<'_> {
    pub fn compile(self, ast: &mut Analysis<'_>, input: &Family<'_>) -> Result<Value, Failure> {
        let fields: Fields = self
            .fields
            .iter()
            .map(|f| (f.path.clone(), f.kind.clone(), f.axes.clone()))
            .collect();
        let mut groups = BTreeMap::<String, Vec<String>>::new();
        let parents = rows(self.live, "links")
            .map(|r| Ok((text(&r[0])?, text(&r[1])?)))
            .collect::<Result<HashMap<_, _>, Failure>>()?;
        let mut graph = Graph::default();
        for r in rows(&self.live["selected"], "edges") {
            let name = text(&r[0])?;
            graph.edges.insert(name.clone(), parents[&name].clone());
            groups.entry(text(&r[1])?).or_default().push(name);
        }
        let mut windows: Names = groups.keys().cloned().collect();
        let mut report: Vec<String> = decode!(input.triggers["report"]);
        report.extend(self.notes.iter().cloned());
        report.extend(self.approvals);
        // Array factory proofs need the exact per-site type intervals and
        // literal cell indices from the live owner pass.
        report.extend(
            rows(self.live, "report")
                .map(text)
                .collect::<Result<Vec<_>, _>>()?,
        );
        for key in ["report", "approvals"] {
            report.extend(
                rows(&self.live["properties"], key)
                    .map(text)
                    .collect::<Result<Vec<_>, _>>()?,
            );
        }
        let mut out = startup::Output::default();
        if !groups.is_empty() || !self.built.is_empty() && !self.builders.is_empty() {
            if let Some(facts) = evidence(input)? {
                graph.private = self.private.clone();
                graph.windows = groups.into_iter().collect();
                graph.built = self.built;
                graph.includes = input.imports.clone();
                graph.clocks = input.clocks.clone().into_iter().collect();
                graph.builders = self.builders;
                let fixed: Vec<(String, String)> = decode!(input.triggers["fixed"]);
                graph.triggers = fixed.into_iter().collect();
                let candidates: Names = graph.builders.iter().map(|(p, _)| p.clone()).collect();
                for (p, role, _) in &fields {
                    if role != "Dialog" {
                        continue;
                    }
                    if candidates.contains(p) && !graph.private.contains(p) {
                        graph.candidate.insert(p.clone(), report.len());
                        report.push(format!(
                            "Partial\tDialog\t{p}\tUI-only builder and live controls"
                        ));
                    } else if windows.contains(p) {
                        report.push(format!("Partial\tDialog\t{p}\tExisting window"));
                    }
                }
                let registry = if facts.families.is_empty() {
                    None
                } else {
                    Some(
                        dialog_bindings::inventory(&input.projection["widgets"])?
                            .compile()
                            .map_err(Failure::InvalidPlan)?,
                    )
                };
                out = startup::bind(
                    &facts,
                    &graph,
                    &fields,
                    &report,
                    registry.as_ref(),
                    |body, key| {
                        ast.guarded_dialog(body.to_owned(), key, false)
                            .map_err(|e| format!("Invalid startup recipe {key}: {e:?}"))
                    },
                )
                .map_err(Failure::InvalidPlan)?;
            }
        }
        let fixed: Names = out.fixed.iter().map(|(p, _, _)| p.clone()).collect();
        windows.extend(fixed.iter().cloned());
        let mut checks = vec![];
        for line in out
            .notes
            .iter()
            .filter(|l| l.starts_with("FixedBounded50\t"))
        {
            checks.extend(startup_rosters::guards(line, &report).map_err(Failure::InvalidPlan)?);
        }
        let (slots, notes) = window_slots::emit(&fields, &windows);
        out.notes.extend(notes);
        let mut steps = vec![];
        for (p, role, axes) in &fields {
            if role != "Dialog" || !windows.contains(p) {
                continue;
            }
            let group = out.groups.iter().find(|r| &r.0 == p);
            let widget = Dialog {
                window: graph.windows.iter().any(|r| &r.0 == p) || !fixed.contains(p),
                builder: graph.builders.iter().any(|r| &r.0 == p),
                atomic: group.map(|r| r.1.clone()),
                once: group.and_then(|r| r.2.clone()),
                fixed: fixed.contains(p),
                fixed_cell: out
                    .cells
                    .iter()
                    .find(|r| &r.0 == p)
                    .map(|r| (r.1.to_string(), r.2.to_string())),
                ..Default::default()
            };
            steps.push(transfer(p, axes, &widget).map_err(Failure::InvalidPlan)?);
        }
        Ok(
            json!({"approvals":out.edits.into_iter().map(|(_, line)| line).collect::<Vec<_>>(),"report":out.notes,"helpers":out.code,"slots":slots,"guards":checks,"steps":steps,"fixed":out.fixed,"cells":out.cells,"atomic":out.groups}),
        )
    }
}

fn transfer(p: &str, axes: &ums_galaxy::transfer::Axes, widget: &Dialog) -> Result<Value, String> {
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let mut parts = vec![];
    let mut checks = vec![];
    for phase in [Phase::Save, Phase::Prepare, Phase::Restore] {
        let row = plan.row(p, "Dialog", axes.clone(), phase)?;
        let out = widget.emit(&plan, &row)?;
        checks.extend(out.checks);
        let mut code = row.begin();
        code.extend(row.finish(&out.code)?);
        parts.push(code.join("\n"));
    }
    Ok(json!([p, parts, checks]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_cell_checks_the_exact_index_and_width() {
        let widget = Dialog {
            window: true,
            fixed: true,
            fixed_cell: Some(("2".into(), "4".into())),
            ..Default::default()
        };
        let result = transfer("menu[i0]", &vec![("i0".into(), "4".into())], &widget).unwrap();
        let guard = result[2][0].as_str().unwrap();
        assert!(guard.contains("i0<4") && guard.contains("i0==2,true"));
        assert!(result[1][2]
            .as_str()
            .unwrap()
            .contains("menu[i0],i0==2,false"));
        assert!(result[1][1].as_str().unwrap().contains("ResolveWindow"));
    }

    #[test]
    fn one_shot_family_retires_later_children_and_checks_each_binding() {
        let widget = Dialog {
            window: true,
            atomic: Some(vec!["labels[i0]".into(), "buttons[i0]".into()]),
            once: Some("OnceClock123".into()),
            ..Default::default()
        };
        let result = transfer("menu[i0]", &vec![("i0".into(), "3".into())], &widget).unwrap();
        let checks = result[2]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap())
            .collect::<String>();
        assert_eq!(checks.matches("UMSF50_FamilySlot").count(), 2);
        assert!(checks.contains("UMSF50_OnceWindow"));
        assert!(result[1][1].as_str().unwrap().contains("UMSX_Retire"));
        assert!(result[1][2].as_str().unwrap().contains("UMSF49_FixedCell"));
    }
}
