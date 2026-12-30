//! A startup menu can outlive a worker's local dialog ID. Preserve only rows
//! with a proven constructor, stable slots and a matching startup trigger.
use super::Names;
use serde_json::Value;
use ums_galaxy::{
    frames::panels::Local,
    inventory::{
        policy::Field,
        startup_controls::{Candidates, Panel, Producer, Slots},
    },
    transfer::startup_controls::{emit, Output},
};
use ums_recovery::Failure;

#[derive(Default)]
pub(in crate::coverage::handlers) struct Startup {
    pub fields: Names,
    pub panels: Vec<Local>,
    pub hosts: Vec<String>,
    pub output: Output,
}
fn slots(record: &Value) -> Result<Slots, Failure> {
    record
        .as_object()
        .ok_or_else(|| Failure::Query("Expected startup slot table".into()))?
        .iter()
        .map(|(i, k)| Ok((i.clone(), text(k)?)))
        .collect()
}
fn text(v: &Value) -> Result<String, Failure> {
    v.as_str()
        .map(String::from)
        .ok_or_else(|| Failure::Query("Invalid startup control identity".into()))
}

pub(in crate::coverage::handlers) fn compile(
    source: &Value,
    triggers: &Value,
    fields: &[Field],
    imports: &Names,
    workers: &[(u32, String, u32)],
) -> Result<Startup, Failure> {
    let mut candidates = Candidates::default();
    if let Some(rows) = source["slots"].as_object() {
        for (name, row) in rows {
            candidates.producers.insert(
                name.clone(),
                Producer {
                    trigger: text(&row[1])?,
                    callback: text(&row[0])?,
                    slots: slots(&row[2])?,
                },
            );
        }
    }
    if let Some(rows) = source["local_panels"].as_array() {
        for row in rows {
            let groups = row[6]
                .as_object()
                .ok_or_else(|| Failure::Query("Missing startup panel groups".into()))?
                .iter()
                .map(|(name, data)| Ok((name.clone(), slots(data)?)))
                .collect::<Result<_, Failure>>()?;
            candidates.panels.push(Panel {
                trigger: text(&row[0])?,
                callback: text(&row[1])?,
                local: text(&row[2])?,
                base: text(&row[3])?,
                slot: text(&row[4])?,
                kind: text(&row[5])?,
                groups,
            });
        }
    }
    if candidates.panels.is_empty() && candidates.producers.is_empty() {
        return Ok(Startup::default());
    }
    candidates.imports = imports.clone();
    for row in triggers["initializers"]
        .as_array()
        .ok_or_else(|| Failure::Query("Missing startup triggers".into()))?
    {
        candidates
            .initializers
            .insert(text(&row[0])?, text(&row[1])?);
    }
    let mut ids = vec![];
    for (id, name, _) in workers {
        ids.push(id.to_string());
        candidates.workers.push(name.clone());
    }
    let diagnostics = fields
        .iter()
        .map(|f| format!("Partial\tControl\t{}\tExisting control", f.path))
        .collect::<Vec<_>>();
    let plan = candidates.plan(fields, &diagnostics);
    let output = emit(&plan, &ids);
    Ok(Startup {
        fields: plan
            .arrays
            .iter()
            .map(|a| format!("{}[i0]", a.field))
            .collect(),
        panels: plan
            .hosts
            .iter()
            .map(|h| (ids[h.owner].clone(), h.local.clone(), h.child.clone()))
            .collect(),
        hosts: plan.hosts.into_iter().map(|h| h.key).collect(),
        output,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_proven_worker_can_rebind_an_anonymous_menu() {
        let data = json!({"local_panels":[["gt_Menu","open","local","buttons","1",
            "c_triggerControlTypeButton",{"buttons":{"1":"c_triggerControlTypeButton"}}]]});
        let triggers = json!({"initializers":[["gt_Menu","open"]]});
        let fields = [Field {
            path: "buttons[i0]".into(),
            kind: "Control".into(),
            axes: vec![("i0".into(), "2".into())],
        }];
        let owners = [(13, "gt_Menu".into(), 1)];
        let valid = compile(&data, &triggers, &fields, &Names::new(), &owners).unwrap();
        assert_eq!(
            valid.panels,
            vec![("13".into(), "local".into(), "buttons[1]".into())]
        );
        assert!(valid.fields.contains("buttons[i0]"));
        assert!(!valid.output.checks.is_empty());
        for workers in [vec![], vec![owners[0].clone(), (14, "gt_Menu".into(), 1)]] {
            let blocked = compile(&data, &triggers, &fields, &Names::new(), &workers).unwrap();
            assert!(blocked.fields.is_empty() && blocked.panels.is_empty());
        }
    }
}
