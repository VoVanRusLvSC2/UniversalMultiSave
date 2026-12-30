//! Loop-generated children are projected only after their owner and axes
//! are known. Shared worker handles require a separate replay guard.
use super::{dialog_families::Inputs, registered_ui::Transfers, Failure};
use std::collections::HashMap;
use ums_galaxy::{
    inventory::{
        factories::{self, Row},
        policy::Field,
    },
    transfer::{
        registered::{Creator, Slot, Widget},
        registry::layout::declaration,
        Names, Routes,
    },
};

pub(super) struct Loops {
    pub parents: Routes,
    sites: HashMap<String, Row>,
    bodies: Routes,
}
impl Loops {
    pub fn bind(input: &Inputs<'_>, fields: &[Field], roots: &Names) -> Result<Self, Failure> {
        let p = input.private;
        let mut plan = factories::Loops {
            observed: fields
                .iter()
                .filter(|f| p.fields.contains_key(&declaration(&f.path)))
                .map(|f| f.path.clone())
                .collect(),
            direct: p.direct.clone(),
            borrowed: p.borrowed.iter().cloned().collect(),
            members: p.members.clone(),
            effects: p.subscriptions.origins.keys().cloned().collect(),
            payloads: p.payloads.keys().cloned().collect(),
            ..Default::default()
        };
        let mut bodies = Routes::new();
        for (key, parent, low, high, body) in &p.repairs {
            let row = Row {
                parent: parent.clone(),
                low: *low,
                high: *high,
                layers: None,
            };
            if plan.children.insert(key.clone(), row).is_some() {
                return Err(Failure::InvalidPlan(format!(
                    "Repeated loop constructor {key}"
                )));
            }
            bodies.insert(key.clone(), body.clone());
        }
        for child in &p.layers_plan {
            let key = declaration(&child.path);
            let row = Row {
                parent: child.parent.clone(),
                low: child.low as i64,
                high: child.high as i64,
                layers: child.slots.as_ref().map(|s| s.columns.clone()),
            };
            if plan.children.insert(key.clone(), row).is_some() {
                return Err(Failure::InvalidPlan(format!(
                    "Repeated layer constructor {key}"
                )));
            }
        }
        let available = plan.repairs(fields, roots);
        if available.len() != plan.children.len() || !plan.missing(&available).is_empty() {
            let bound: Names = available.iter().map(|r| r.1.clone()).collect();
            let missing: Vec<_> = plan
                .children
                .keys()
                .filter(|k| !bound.contains(*k))
                .collect();
            return Err(Failure::InvalidPlan(format!(
                "Incomplete loop family: {missing:?}"
            )));
        }
        let parents = available
            .into_iter()
            .map(|(path, key)| (path, plan.children[&key].parent.clone()))
            .collect();
        Ok(Self {
            sites: plan.children,
            parents,
            bodies,
        })
    }
    pub fn emit(
        &self,
        input: &Inputs<'_>,
        fields: &[Field],
        profiles: &HashMap<String, (String, u32)>,
        steps: &mut Vec<Vec<String>>,
        notes: &mut Vec<String>,
    ) -> Result<(), Failure> {
        let p = input.private;
        let mut emitter = Transfers::new(self.parents.keys().cloned().collect(), false);
        emitter.loops(p.borrowed.iter().cloned().collect());
        for field in fields {
            let path = &field.path;
            let Some(parent) = self.parents.get(path) else {
                continue;
            };
            let key = declaration(path);
            let site = &self.sites[&key];
            let (low, high) = (site.low as usize, site.high as usize);
            let borrowed = p.borrowed.contains(&key);
            let mut slot = Slot {
                kind: field.kind.clone(),
                borrowed,
                ..Default::default()
            };
            if borrowed {
                // The constructor plan already owns the BorrowedReplay49 record.
                slot.replay_parent = parent.clone();
            }
            let body = self.bodies.get(&key);
            if site.layers.is_none() && body.is_none() {
                return Err(Failure::InvalidPlan(format!("Missing loop recipe {path}")));
            }
            steps.push(emitter.emit(field, notes, Some(&slot), |_| Widget {
                parent: parent.clone(),
                positioned: true,
                payload: p.payloads.get(path).cloned(),
                native: profiles.get(path).map(|p| p.0.clone()),
                creator: Some(match &site.layers {
                    Some(columns) => Creator::Layers {
                        low,
                        high,
                        columns: columns.iter().flatten().copied().collect(),
                    },
                    None => Creator::Loop {
                        low,
                        high,
                        code: body.cloned().unwrap_or_default(),
                    },
                }),
                ..Default::default()
            })?);
        }
        Ok(())
    }
}
