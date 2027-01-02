//! Construct the split-control evidence before resolving child factories.
//! One pass checks every writer and click listener. The resulting plans
//! own either a child recipe or a typed control under a window recipe.
use super::{
    dialog_bindings::click_routes,
    dialog_families::{invalid, text, Inputs},
    Failure,
};
use serde_json::{json, Value};
use ums_galaxy::inventory::policy::Field;
use ums_galaxy::transfer::{
    builder::bind::{output::Update, Source},
    owners::{self, Owner},
    registry::packed::stock,
    registry::{
        layout::declaration,
        subscriptions::{registered_wildcards, Events, Owners},
    },
    surface::{Control, Position},
    Names, Phase, Plan, Routes,
};

#[derive(Default)]
pub(super) struct Builders {
    pub raw: Routes,
    parents: Routes,
    displaced: Names,
    decoration: Routes,
    checked: Names,
    notes: Vec<String>,
    clicks: Vec<String>,
    active: Vec<String>,
    extra: Vec<String>,
}

fn rows<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> {
    v[k].as_array().into_iter().flatten()
}

impl Builders {
    fn active_buttons(&mut self, input: &Inputs<'_>, split: &Names) -> Result<(), Failure> {
        let w = &input.projection["widgets"];
        if !rows(w, "pointerListeners")
            .any(|r| r[1].as_str().is_some_and(|s| s.starts_with("ActiveClick:")))
        {
            return Ok(());
        }
        let events = Events {
            pointers: registered_wildcards(
                serde_json::from_value(w["subscriptionCounts"].clone()).map_err(invalid)?,
                serde_json::from_value(w["pointerListeners"].clone()).map_err(invalid)?,
            )
            .into(),
            indexed: serde_json::from_value(w["indexedClicks"].clone()).map_err(invalid)?,
            reverse: if w["reverseClicks"].is_array() {
                serde_json::from_value(w["reverseClicks"].clone()).map_err(invalid)?
            } else {
                vec![]
            },
            ..Default::default()
        };
        let fixed: Vec<(String, String)> =
            serde_json::from_value(input.triggers["fixed"].clone()).map_err(invalid)?;
        let owners = Owners::from_triggers(&fixed.into_iter().collect())
            .with_player_bindings(rows(input.triggers, "report").filter_map(Value::as_str));
        let mut buttons = split
            .iter()
            .filter(|p| {
                p.contains('[')
                    && self
                        .raw
                        .get(*p)
                        .is_some_and(|t| t == "c_triggerControlTypeButton")
            })
            .collect::<Vec<_>>();
        buttons.sort();
        let mut effects = std::collections::HashMap::new();
        for row in rows(w, "controlEffects") {
            effects
                .entry(text(&row[0])?)
                .and_modify(|v| *v = None)
                .or_insert(Some(row));
        }
        for path in buttons {
            let name = declaration(path);
            let Some(Some(row)) = effects.get(&name) else {
                continue;
            };
            let (_, fact) = super::dialog_bindings::effects(row)?;
            if fact.makers != ["libNtve_gf_CreateDialogItemButton"] || !fact.escapes.is_empty() {
                continue;
            }
            if let Some(records) =
                events.projected_active(path, &fact.events.into_iter().collect(), &owners)
            {
                self.active.extend(records);
            }
        }
        Ok(())
    }

    pub fn collect(input: &Inputs<'_>, live: &Value) -> Result<Self, Failure> {
        let mut data = Self {
            notes: serde_json::from_value(live["report"].clone()).map_err(invalid)?,
            ..Self::default()
        };
        let mut split = Names::new();
        for r in rows(live, "links") {
            if let Some(kind) = r[3].as_str() {
                let p = text(&r[0])?;
                data.raw.insert(p.clone(), kind.into());
                data.parents.insert(p, text(&r[1])?);
            }
        }
        for r in &data.notes {
            let mut cols = r.split('\t');
            let (Some(tag), Some("Control"), Some(p)) = (cols.next(), cols.next(), cols.next())
            else {
                continue;
            };
            match tag {
                "ProjectedChild48" | "SplitChild48" => {
                    split.insert(p.into());
                }
                "Displaced48" => {
                    data.displaced.insert(p.into());
                }
                "CheckedRoute49" => {
                    data.checked.insert(p.into());
                }
                _ => {}
            }
        }
        if split.is_empty() {
            data.raw.clear();
            return Ok(data);
        }
        data.clicks = click_routes(input, &data.raw.keys().cloned().collect(), &split, false)?;
        data.active_buttons(input, &split)?;
        let facts = rows(&input.projection["widgets"], "decorations")
            .map(|r| serde_json::from_value(r.clone()).map_err(invalid))
            .collect::<Result<Vec<_>, _>>()?;
        (data.decoration, data.extra) = stock::bind(
            facts,
            &data.notes,
            &data.raw,
            &data.parents,
            &data.displaced,
            input.imports,
        )
        .map_err(Failure::InvalidPlan)?;
        for p in &data.checked {
            if data
                .raw
                .get(p)
                .is_some_and(|k| k == "c_triggerControlTypeCheckBox")
            {
                data.decoration.insert(p.clone(), "CheckBox".into());
            }
        }
        data.raw.retain(|p, _| split.contains(p));
        Ok(data)
    }

    pub fn attach(
        &self,
        input: &Inputs<'_>,
        source: &mut Source,
        report: &mut Vec<String>,
    ) -> Result<(), Failure> {
        if self.raw.is_empty() {
            return Ok(());
        }
        source.evidence.raw = self.raw.clone();
        source.evidence.excluded = self.displaced.clone();
        source.aliases = input
            .selections
            .bindings
            .iter()
            .filter(|(_, (_, owner, _))| {
                self.raw.contains_key(owner) && !self.displaced.contains(owner)
            })
            .map(|(p, (_, owner, _))| (p.clone(), owner.clone()))
            .collect();
        report.extend(
            self.notes
                .iter()
                .chain(&self.clicks)
                .chain(&self.active)
                .chain(&self.extra)
                .cloned(),
        );
        for f in input.controls {
            if self.raw.contains_key(&f.path) {
                report.push(format!("Partial\tControl\t{}\tExisting control", f.path));
            }
        }
        for (i, line) in stock::describe(report, &self.decoration) {
            report[i] = line;
        }
        let w = &input.projection["widgets"];
        for r in rows(w, "gridAnchors") {
            source.grid_links.push((text(&r[0])?, text(&r[1])?));
        }
        for r in rows(w, "slotEffects") {
            let (site, maker, baseline, writes) =
                serde_json::from_value(r.clone()).map_err(invalid)?;
            source
                .mixed
                .initial
                .entry(site)
                .or_default()
                .push((maker, baseline, writes));
        }
        for r in rows(w, "slotWrites") {
            source
                .mixed
                .writes
                .push(serde_json::from_value(r.clone()).map_err(invalid)?);
        }
        for r in rows(w, "localClicks") {
            source
                .mixed
                .clicks
                .push(serde_json::from_value(r.clone()).map_err(invalid)?);
        }
        Ok(())
    }

    pub fn apply(
        &mut self,
        controls: &[Field],
        bindings: &Update,
        live: &mut Value,
    ) -> Result<(), Failure> {
        let mut steps = vec![];
        let marked = |tag: &str| {
            self.notes
                .iter()
                .filter_map(|row| {
                    let mut cols = row.split('\t');
                    (cols.next()? == tag)
                        .then(|| cols.nth(1))
                        .flatten()
                        .map(str::to_owned)
                })
                .collect::<Names>()
        };
        let guards = marked("CursorGuard49");
        let starts = marked("CursorStartup49");
        let plan = Plan {
            expanded: true,
            ..Default::default()
        };
        for f in controls {
            let p = &f.path;
            let Some(native) = self.raw.get(p) else {
                continue;
            };
            let parent = &self.parents[p];
            let built = bindings.built.get(p).filter(|r| r.2 == "Raw48");
            let decoration = self.decoration.get(p).map(|p| owners::decoration_guard(p));
            if built.is_none() && decoration.is_none() {
                continue;
            }
            if built.is_some_and(|r| r.0 != *native || r.1 != *parent) {
                return Err(Failure::InvalidPlan(format!(
                    "Builder ownership mismatch for {p}"
                )));
            }
            let cursor = guards.contains(p)
                && (built.is_some() || decoration.is_some() && starts.contains(p));
            if cursor {
                self.extra
                    .push(format!("CursorOwner49\tControl\t{p}\t{parent}"));
            }
            let grid = bindings.grids.get(p);
            let sample = bindings.samples.get(p).copied();
            let owner = Owner {
                parent: parent.clone(),
                kind: Some(native.clone()),
                rebuild: true,
                cursor,
                built: built.is_some(),
                decoration,
                sibling: grid
                    .map(|s| owners::grid_key(s))
                    .transpose()
                    .map_err(Failure::InvalidPlan)?,
                sample: sample.map(|s| s as usize),
                ..Default::default()
            };
            let control = Control {
                built: built.cloned(),
                position: Some(Position {
                    absolute: bindings.absolute.contains(p),
                    cursor: cursor.then(|| parent.clone()),
                    grid: grid.cloned(),
                    native: native.clone(),
                    owner: parent.clone(),
                    decoration,
                    sample: sample.map(|s| s.to_string()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let row = plan
                .row(p, "Control", f.axes.clone(), Phase::Save)
                .map_err(Failure::InvalidPlan)?;
            let capture = control
                .capture(&plan, &row, &row.key_line)
                .map_err(Failure::InvalidPlan)?;
            let save = super::live_ui::transfer_loop(&row, &owner.guard(&row, &capture.code))?;
            let check = owner
                .preflight(&row, &row.key_line)
                .map_err(Failure::InvalidPlan)?;
            steps.push(json!([
                p,
                save,
                check.join("\n"),
                capture.readback.join("\n")
            ]));
        }
        for line in &self.active {
            if line
                .split('\t')
                .nth(2)
                .is_some_and(|path| bindings.built.contains_key(path))
            {
                self.extra.push(line.clone());
            }
        }
        live["constructed"] = json!({"steps":steps,"report":self.extra});
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Builders, Field) {
        let mut b = Builders::default();
        b.raw
            .insert("icon".into(), "c_triggerControlTypeImage".into());
        b.parents.insert("icon".into(), "panel".into());
        b.decoration.insert("icon".into(), "Image".into());
        b.notes.push("CursorGuard49\tControl\ticon\tpanel".into());
        (
            b,
            Field {
                path: "icon".into(),
                kind: "Control".into(),
                axes: vec![],
            },
        )
    }
    #[test]
    fn cursor_owner_requires_startup_proof_for_the_same_decoration() {
        for target in ["other", "icon"] {
            let (mut b, field) = fixture();
            b.notes.push(format!(
                "CursorStartup49\tControl\t{target}\tpanel\tprovider"
            ));
            let mut output = json!({});
            b.apply(&[field], &Update::default(), &mut output).unwrap();
            let step = &output["constructed"]["steps"][0];
            for index in 1..=3 {
                assert_eq!(
                    step[index].as_str().unwrap().contains("UMSF49_CursorOwner"),
                    target == "icon"
                );
            }
        }
    }

    #[test]
    fn conflicting_recipe_never_publishes_a_transfer() {
        let (mut b, field) = fixture();
        let mut plans = Update::default();
        plans.built.insert(
            "icon".into(),
            (
                "c_triggerControlTypeImage".into(),
                "other".into(),
                "Raw48".into(),
            ),
        );
        let mut output = json!({});
        assert!(b.apply(&[field], &plans, &mut output).is_err());
        assert!(output.get("constructed").is_none());
    }
}
