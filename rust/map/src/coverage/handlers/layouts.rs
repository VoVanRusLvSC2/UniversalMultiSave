//! Lower XML control recipes from the same Recovery tree as the field inventory.
//! Do not reconstruct a slot from an integer ID or an inferred control name.
use crate::library::surfaces;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::{
    inventory::{
        policy::Field,
        stock::{
            layouts::{self, Recipes},
            Child, Roster, Rule, Slots, Startup,
        },
    },
    transfer::{
        panels::{Hooks, Position as Origin},
        surface::{Control, Frame, Panel, Position},
        Names, Phase, Plan, Routes,
    },
};

#[cfg(test)]
mod replay;
mod transitions;

/// Retain the constructor proof for native emission. Slot and attachment
/// guards belong to the family and must run once, outside the per-field loop.
#[derive(Default)]
pub(super) struct Linked {
    pub controls: BTreeMap<String, Control>,
    pub initial_frames: crate::library::layout::Constants,
    // The pipeline emits per-field bindings during capture and preparation.
    // Keep only family-level evidence here to avoid publishing each binding twice.
    pub notes: Vec<String>,
    pub approvals: BTreeMap<String, String>,
    pub checks: Vec<String>,
    pub readback: Vec<String>,
}

#[derive(Default)]
pub(super) struct External {
    pub rules: crate::library::projection::LayoutRows,
    pub verified: crate::library::layout::Verified,
    pub transitions: crate::library::layout::Transitions,
    pub constants: crate::library::layout::Constants,
}

#[derive(Default)]
pub(super) struct Facts {
    pub destroys_all: bool,
    pub rules: HashMap<String, Vec<Rule>>,
    surface: surfaces::Evidence,
    positioned: Names,
    live: Names,
    origins: Vec<Origin>,
    arrays: Vec<Roster>,
    children: Vec<Child>,
}

fn rows<'a>(tree: &'a Value, key: &str) -> Result<&'a [Value], String> {
    match tree.get(key) {
        None => Ok(&[]),
        Some(Value::Array(entries)) => Ok(entries),
        _ => Err(format!("Invalid Recovery list {key}")),
    }
}

fn chain(row: &Value, start: usize) -> Result<Vec<String>, String> {
    row.as_array()
        .and_then(|a| a.get(start..))
        .ok_or("Missing XML startup chain")?
        .iter()
        .map(|s| {
            s.as_str()
                .map(String::from)
                .ok_or_else(|| "Invalid XML startup name".into())
        })
        .collect()
}

fn decode<T: serde_core::de::DeserializeOwned>(v: &Value) -> Result<T, String> {
    serde_json::from_value(v.clone()).map_err(|e| format!("Invalid XML binding: {e}"))
}

impl Facts {
    pub fn read(tree: &Value) -> Result<Self, String> {
        let Some(entries) = tree.get("stockRecipes") else {
            return Ok(Self::default());
        };
        let recipes: Recipes = decode(entries)?;
        if recipes.is_empty() {
            return Ok(Self::default());
        }
        let widgets = &tree["widgets"];
        let positioned: Names = tree
            .get("positionedLayouts")
            .map(decode)
            .transpose()?
            .unwrap_or_default();
        let positions: Vec<layouts::Startup> = widgets
            .get("startupPositions")
            .map(decode)
            .transpose()?
            .unwrap_or_default();
        let (paths, live) = layouts::resolve(&recipes, positioned.clone(), positions.clone())?;
        let mut rules = HashMap::new();
        for (path, (_, items)) in paths.into_iter().zip(recipes) {
            // Keep authored order for runtime branches. Only the schema sorts rules.
            if rules.insert(path.clone(), items).is_some() {
                return Err(format!("Duplicate XML route {path}"));
            }
        }
        let origins = positions
            .into_iter()
            .map(|(field, path, writes, callback, trigger, sized)| Origin {
                field,
                path,
                writes,
                callback,
                trigger,
                sized,
            })
            .collect();
        let mut arrays = vec![];
        for r in rows(widgets, "stockSlots")? {
            arrays.push(Roster {
                name: decode(&r[0])?,
                width: decode(&r[1])?,
                sized: decode(&r[2])?,
                chain: chain(r, 4)?,
            });
        }
        let mut children = vec![];
        for r in rows(widgets, "stockParts")? {
            children.push(Child {
                name: decode(&r[0])?,
                panel: decode(&r[1])?,
                kind: decode(&r[2])?,
                base: decode(&r[3])?,
                offset: decode(&r[4])?,
                range: decode(&r[5])?,
                writes: decode(&r[6])?,
                chain: chain(r, 7)?,
            });
        }
        let surface = surfaces::Evidence {
            panels: tree
                .get("panelSurfaces")
                .map(decode)
                .transpose()?
                .unwrap_or_default(),
            edges: tree
                .get("startupEdges")
                .map(decode)
                .transpose()?
                .unwrap_or_default(),
            ..Default::default()
        };
        Ok(Self {
            destroys_all: false,
            surface,
            rules,
            live,
            positioned,
            origins,
            arrays,
            children,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn compile(
        mut self,
        fields: Vec<Field>,
        triggers: &Value,
        shared: Names,
        imports: &Names,
        includes: &Names,
        folder: &std::path::Path,
        imported: External,
    ) -> Result<(Value, Linked), String> {
        let mut external = Names::new();
        let mut passive = Names::new();
        let mut constants = BTreeMap::new();
        let mut transparent = Names::new();
        for (field, rules) in imported.rules {
            if let [(indices, ty, layout)] = rules.as_slice() {
                if indices.is_empty() && !field.contains('[') {
                    external.insert(field.clone());
                    if let Some(recipe) = imported.constants.get(&field) {
                        if recipe.kind == *ty
                            && recipe.layout == *layout
                            && !shared.contains(&field)
                            && !imported.transitions.contains_key(&field)
                        {
                            passive.insert(field.clone());
                            constants.insert(field.clone(), recipe.caption.clone());
                        }
                    }
                    if imported
                        .verified
                        .1
                        .get(&field)
                        .is_some_and(|(k, path)| k == ty && path == layout)
                    {
                        passive.insert(field.clone());
                    }
                }
                if imported.verified.0.get(&field) == Some(layout) {
                    transparent.insert(field.clone());
                }
            }
            self.rules.insert(field, rules);
        }
        if self.destroys_all {
            let deferred = self.rules.keys().collect::<std::collections::BTreeSet<_>>();
            return Ok((
                json!({"steps":[],"notes":[],"helpers":[],"modules":[],"readback":[],"checks":[],
                "deferred":deferred,"reason":"DialogControlDestroyAll invalidates XML bindings"}),
                Linked::default(),
            ));
        }
        let mut fixed = Routes::new();
        let mut duplicates = Names::new();
        for (handle, callback) in decode::<Vec<(String, String)>>(&triggers["fixed"])? {
            if fixed.insert(handle.clone(), callback).is_some() {
                duplicates.insert(handle);
            }
        }
        fixed.retain(|name, _| !duplicates.contains(name));
        let mut report: Vec<String> = decode(&triggers["report"])?;
        let mut bindings = HashMap::new();
        let mut axes = BTreeMap::new();
        for field in &fields {
            if let Some(rules) = self.rules.get(&field.path) {
                if let [(indices, kind, layout)] = rules.as_slice() {
                    if indices.is_empty() {
                        bindings.insert(field.path.clone(), (kind.clone(), layout.clone()));
                    }
                }
                report.push(format!(
                    "Partial\tControl\t{}\tStock layout with {} binding rules.",
                    field.path,
                    rules.len()
                ));
            } else {
                report.push(format!(
                    "Partial\tControl\t{}\tExisting control",
                    field.path
                ));
            }
            if axes
                .insert(field.path.clone(), field.axes.clone())
                .is_some()
                && self.rules.contains_key(&field.path)
            {
                return Err(format!("Duplicate XML control declaration {}", field.path));
            }
        }
        let mut approvals = BTreeMap::new();
        for (path, count) in &imported.transitions {
            if external.contains(path) && transparent.contains(path) && !shared.contains(path) {
                approvals.insert(path.clone(),format!("Supported\tControl\t{path}\tXML transition. {count} isolated fade sites, inherited transparency, binding and per-seat journal checked."));
            }
        }
        let mut visibility = HashMap::new();
        let mut notes = Vec::new();
        if !self.surface.panels.is_empty() {
            self.surface.routes = self.rules.clone();
            self.surface.includes = includes.clone();
            self.surface.startup = decode(&triggers["uiOwners"])?;
            self.surface.permanent = decode::<Vec<(String, String)>>(&triggers["dispatchable"])?
                .into_iter()
                .collect();
            for (row, msg, key, layout, initial, note) in self.surface.bind(Some(folder), &report) {
                approvals.insert(key.clone(), msg.clone());
                report[row] = msg;
                if initial == -1 {
                    self.live.insert(key.clone());
                }
                visibility.insert(key, (layout, initial.to_string()));
                notes.push(note);
            }
        }
        let hooks = Hooks {
            positions: self.origins,
            bindings,
            triggers: fixed.clone(),
            excluded: shared.clone(),
        };
        let stationary = hooks.stationary();
        external.extend(stationary.iter().cloned());
        passive.extend(stationary);
        for path in &passive {
            let prefix = format!("Partial\tControl\t{path}\tStock layout with 1 binding rules.");
            let mut candidates = report.iter_mut().filter(|line| line.starts_with(&prefix));
            if let (Some(row), None) = (candidates.next(), candidates.next()) {
                *row = match constants.get(path) {
                    Some(Some(_)) => format!("Supported\tControl\t{path}\tImmutable XML label. Localized initializer replayed. Script isolation, vacancy, path and type checked. Rendered text is not readable."),
                    Some(None) => format!("Supported\tControl\t{path}\tHidden XML panel. Local Show/Hide controllers have no script activation. Vacancy, path and type checked. Children tracked separately."),
                    None => format!("Supported\tControl\t{path}\tPassive XML binding. Script isolation, vacancy, path and engine type checked."),
                };
                approvals.insert(path.clone(), row.clone());
            }
        }
        let geometry = hooks.geometry(&self.live, &report);
        for ((path, ..), (index, message)) in geometry.hooks.iter().zip(geometry.updates) {
            approvals.insert(path.clone(), message.clone());
            report[index] = message;
        }
        let startup = Startup::new(fields, fixed, shared, imports.clone(), report);
        let arrays = startup.arrays(self.arrays, &self.rules, &self.positioned, &external);
        let mut checks = vec![];
        let mut readback = vec![];
        let mut helpers = vec![];
        if !imported.transitions.is_empty() {
            helpers.push(
                include_str!("../../../../../src/ums_scenario/galaxy/TransparentCurve50.galaxy")
                    .to_string(),
            );
        }
        notes.extend(geometry.notes);
        let mut slots = BTreeMap::new();
        for edit in arrays {
            notes.push(edit.note);
            let (field, plan) = edit.value;
            approvals.insert(field.clone(), edit.message);
            slots.insert(field, plan);
        }
        let mut targets = HashMap::new();
        for (field, slot) in &slots {
            helpers.push(slot.render(field));
            checks.push(slot.guard(field, 1));
            readback.push(slot.guard(field, 2));
            targets.insert(field.clone(), slot.cells.iter().map(|(i, _)| *i).collect());
        }
        let parents = geometry
            .hooks
            .iter()
            .filter(|h| !h.3)
            .map(|h| h.0.clone())
            .collect();
        let mut attached = Names::new();
        for change in startup.attachments(self.children, &parents, &targets) {
            notes.push(change.note);
            checks.push(change.value.guard(true));
            readback.push(change.value.guard(false));
            approvals.insert(change.value.path.clone(), change.message);
            attached.insert(change.value.path);
        }
        let mut linked = Linked {
            initial_frames: imported
                .constants
                .into_iter()
                .filter(|(path, _)| constants.contains_key(path))
                .collect(),
            notes: notes.clone(),
            approvals,
            checks: checks.clone(),
            readback: readback.clone(),
            ..Default::default()
        };
        let mut steps = vec![];
        let plan = Plan::default();
        for (path, dims) in axes {
            let rules = self.rules.get(&path);
            if rules.is_none() && !attached.contains(&path) {
                continue;
            }
            let panel =
                geometry
                    .hooks
                    .iter()
                    .find(|h| h.0 == path)
                    .map(|(_, layout, sized, button)| {
                        (
                            layout.clone(),
                            if *button {
                                Panel::Button
                            } else if *sized {
                                Panel::Sized
                            } else {
                                Panel::Plain
                            },
                        )
                    });
            let positioned = self.live.contains(&path) || slots.contains_key(&path);
            if positioned {
                linked.notes.push(format!("StockPosition\tControl\t{path}"));
            }
            let control = Control {
                frames: rules.map(|rules| {
                    rules
                        .iter()
                        .map(|(indices, ty, xml)| Frame {
                            axes: indices.clone(),
                            kind: ty.clone(),
                            layout: xml.clone(),
                        })
                        .collect()
                }),
                slot: slots.contains_key(&path).then(|| Slots::symbol(&path)),
                surface: visibility.remove(&path),
                panel,
                position: positioned.then(Position::default),
                passive: passive.contains(&path),
                initial_caption: constants.remove(&path).flatten(),
                transition: imported.transitions.contains_key(&path),
                external: external.contains(&path),
                transparent: transparent.contains(&path),
                ..Default::default()
            };
            let save = plan.row(&path, "Control", dims.clone(), Phase::Save)?;
            let prepare = plan.row(&path, "Control", dims, Phase::Prepare)?;
            let capture = control.capture(&plan, &save, &save.key_line)?;
            let restore = control.prepare(&plan, &prepare);
            let mut write = save.begin();
            write.extend(save.finish(&capture.code)?);
            let mut load = prepare.begin();
            load.extend(prepare.finish(&restore.code)?);
            checks.extend(capture.checks);
            // The loop, bank key and readback are a single assertion. Matching
            // them individually could accept another field's loop or key.
            if !capture.readback.is_empty() {
                readback.push(capture.readback.join("\n"));
            }
            notes.extend(capture.report);
            notes.extend(restore.report);
            linked.controls.insert(path.clone(), control);
            steps.push(json!([path, write.join("\n"), load.join("\n")]));
        }
        Ok((
            json!({"steps":steps,"checks":checks,"readback":readback,"helpers":helpers,"modules":layouts::runtime(&notes),"notes":notes}),
            linked,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input() -> Value {
        json!({
            "stockRecipes":[["bar",[
                [["2"],"c_triggerControlTypeButton","\"UI/B\""],
                [["0"],"c_triggerControlTypeButton","\"UI/A\""]]],
                ["panel",[[[],"c_triggerControlTypePanel","\"UI/Panel\""]]]],
            "positionedLayouts":["bar","panel"],
            "widgets":{
                "startupPositions":[["panel","\"UI/Panel\"",1,"Init","ready",false]],
                "stockSlots":[["bar",3,false,0,"Init","ready","InitMap"]],
                "stockParts":[["icon","panel","c_triggerControlTypeImage","bar",2,null,1,"Init","ready","InitMap"]]
            }
        })
    }

    fn emit(tree: Value, destroy: bool) -> Value {
        fixture(tree, destroy).0
    }

    fn fixture(tree: Value, destroy: bool) -> (Value, Linked) {
        let mut facts = Facts::read(&tree).unwrap();
        facts.destroys_all = destroy;
        let fields = ["bar[i0]", "panel", "icon"]
            .into_iter()
            .map(|name| Field {
                path: name.into(),
                kind: "Control".into(),
                axes: if name.contains('[') {
                    vec![("i0".into(), "3".into())]
                } else {
                    vec![]
                },
            })
            .collect();
        let startup = json!({"fixed":[["ready","Init"]],
            "report":["Supported\ttrigger\tready\tSingle startup binding Init, TriggerAddEventMapInit."]});
        facts
            .compile(
                fields,
                &startup,
                Names::new(),
                &Names::new(),
                &Names::new(),
                std::path::Path::new("."),
                External::default(),
            )
            .unwrap()
    }

    #[test]
    fn only_accepted_xml_recipes_have_a_native_verdict() {
        let (_, linked) = fixture(input(), false);
        for (path, detail) in [
            ("bar[i0]", "Startup layout array."),
            ("panel", "Startup panel, position only"),
            ("icon", "Startup panel child."),
        ] {
            assert!(linked.approvals[path]
                .starts_with(&format!("Supported\tControl\t{path}\t{detail}")));
        }
        assert!(linked
            .notes
            .iter()
            .any(|r| r == "StockPosition\tControl\tbar[i0]"));
        assert!(!linked
            .notes
            .iter()
            .any(|r| r.starts_with("LayoutBinding\t")));
        let mut bad = input();
        bad["widgets"]["stockSlots"][0][6] = json!("foreign");
        let (_, linked) = fixture(bad, false);
        assert!(linked.approvals.contains_key("panel"));
        assert!(!linked.approvals.contains_key("bar[i0]"));
        assert!(!linked.approvals.contains_key("icon"));
        assert!(fixture(input(), true).1.approvals.is_empty());
    }

    #[test]
    fn passive_proof_needs_stationary_geometry_and_known_startup() {
        let mut data = input();
        data["positionedLayouts"] = json!(["bar"]);
        data["widgets"]["startupPositions"][0][2] = json!(0);
        let (_, linked) = fixture(data.clone(), false);
        assert!(linked.controls["panel"].passive && linked.controls["panel"].external);
        assert!(linked.approvals["panel"].contains("Passive XML binding."));
        data["widgets"]["startupPositions"][0][3] = json!("unbound");
        let (_, linked) = fixture(data, false);
        assert!(!linked.controls["panel"].passive);
        assert!(!linked.approvals.contains_key("panel"));
    }

    #[test]
    fn sparse_slots_emit_authored_branches_guards_and_attached_fields() {
        let result = emit(input(), false);
        let rows = result["steps"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        assert!(result["modules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|source| source.as_str().unwrap().contains("bool UMSF50_StockPart(")));
        let restore = rows[0][2].as_str().unwrap();
        assert!(restore.find("i0==2").unwrap() < restore.find("i0==0").unwrap());
        assert!(!restore.contains("i0==1"));
        assert_eq!(rows[1][0], "icon");
        assert!(rows[1][1]
            .as_str()
            .unwrap()
            .contains("UMSX_Control(k,icon,true)"));
        assert!(result["readback"].to_string().contains("bar[2]"));
        assert!(!result["checks"].to_string().contains("bar[2]"));
        let mut missing_root = input();
        missing_root["widgets"]["stockSlots"][0][6] = json!("Other");
        assert_eq!(
            emit(missing_root, false)["steps"].as_array().unwrap().len(),
            2
        );
        let mut hole = input();
        hole["widgets"]["stockParts"][0][4] = json!(1);
        assert_eq!(emit(hole, false)["steps"].as_array().unwrap().len(), 2);
    }
    #[test]
    fn reject_ambiguous_routes_and_defer_destroyed_layouts() {
        let mut tree = input();
        let duplicate = tree["stockRecipes"][0].clone();
        tree["stockRecipes"].as_array_mut().unwrap().push(duplicate);
        assert!(Facts::read(&tree).is_err());
        let result = emit(input(), true);
        assert_eq!(result["steps"], json!([]));
        assert_eq!(result["deferred"], json!(["bar[i0]", "panel"]));
    }
}
