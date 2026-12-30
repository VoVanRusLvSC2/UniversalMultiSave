//! A button suffix changes drawing order if only part of it is rebound.
//! Prove the split anchor and every callback before publishing any factory.
use super::{
    invalid, rows, text, Factory, Failure, Object, Owners, Routes, Shared, Stock, Uses, Value,
};
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::transfer::{
    builder::bind::Source,
    projection::Effects,
    registry::Registry,
    shared_factory::{self, Constructor, Parent},
    shared_retirement::State,
    Names,
};

type Buttons = Vec<(String, Vec<String>)>;
const LABEL: &str = "c_triggerControlTypeLabel";
pub(super) struct Group<'a> {
    pub tree: &'a Value,
    pub owners: &'a Owners,
    pub state: &'a State,
    pub registry: &'a Registry,
    pub uses: &'a Uses,
    pub widths: &'a HashMap<String, usize>,
}
impl Group<'_> {
    /// Only accept a label outside the exact replay interval. A handle
    /// overwritten by replay cannot also own the ordered button suffix.
    fn anchor(&self, label: &str) -> Result<Option<(String, Vec<String>)>, Failure> {
        let shape = format!("{label}[]");
        let path = format!("{label}[i0]");
        let Some(child) = self.registry.controls.get(&shape) else {
            return Ok(None);
        };
        if !child.gap(true).is_empty()
            || child.destroyed
            || child.sites.len() != 1
            || child.kinds() != Names::from([LABEL.to_string()])
            || child.registrations.len() != 1
        {
            return Ok(None);
        }
        let mut hosts = self.registry.dialogs.iter().filter(|(_, r)| {
            !r.unknown_write && !r.destroyed && r.sites.values().eq(child.sites.values())
        });
        let Some((parent, _)) = hosts.next() else {
            return Ok(None);
        };
        if hosts.next().is_some()
            || self.state.excluded.contains(parent)
            || self.state.excluded.contains(label)
            || self.owners.contains_key(parent)
            || parent.contains('[')
        {
            return Ok(None);
        }
        let spec = &self.tree["split_children"][parent];
        if spec[0].as_str().is_none() || spec[0] != self.tree["dialogs"][parent] {
            return Ok(None);
        }
        let start: usize = decode!(spec[1]);
        let end: usize = decode!(spec[2]);
        let w = &self.tree["widgets"];
        let Some(site) = rows(w, "rawControls").find(|r| {
            r[0].as_u64()
                .is_some_and(|i| child.sites.contains_key(&(i as usize)))
        }) else {
            return Ok(None);
        };
        let Some(at) = site[3].as_u64() else {
            return Ok(None);
        };
        if start >= end
            || (start..end).contains(&(at as usize))
            || (start..end).contains(&child.registrations[0])
        {
            return Ok(None);
        }
        let mut source = Source::default();
        source.evidence.raw.insert(path.clone(), LABEL.into());
        source.evidence.external = self.state.excluded.clone();
        for row in rows(w, "controlEffects").filter(|r| r[0] == shape) {
            source.sites.effects.push((
                shape.clone(),
                Effects {
                    makers: decode!(row[1]),
                    writes: decode!(row[2]),
                    events: decode!(row[3]),
                    escapes: decode!(row[4]),
                    baseline: decode!(row[5]),
                },
            ));
        }
        let split = format!("SplitChild48\tControl\t{path}\t{parent}");
        let report = [
            split.clone(),
            format!("Partial\tControl\t{path}\tExisting control"),
        ];
        let update = source
            .compile(self.registry, &report)
            .map_err(Failure::InvalidPlan)?;
        if !update
            .edits
            .iter()
            .any(|(i, l)| *i == 1 && l.starts_with("Supported\t"))
            || !matches!(update.built.get(&path),Some((kind,host,codec)) if kind==LABEL && host==parent && codec=="Raw48")
        {
            return Ok(None);
        }
        let mut records = vec![split];
        records.extend(update.records);
        Ok(Some((parent.clone(), records)))
    }

    pub fn bind(self, mut routes: Routes, notes: &mut Vec<String>) -> Result<Vec<Value>, Failure> {
        let mut output = vec![];
        let groups: Vec<(String, Buttons)> = decode!(self.tree["attachedButtons"]);
        for row in rows(self.tree, "sharedComparisons") {
            routes.compare(
                text(&row[0])?,
                (
                    text(&row[1])?,
                    text(&row[2])?,
                    text(&row[3])?,
                    text(&row[4])?,
                ),
            );
        }
        for row in rows(&self.tree["widgets"], "localClicks") {
            routes.alias(text(&row[0])?, text(&row[1])?, text(&row[2])?);
        }
        let mut counts = BTreeMap::new();
        for (_, buttons) in &groups {
            for (name, _) in buttons {
                *counts.entry(name.clone()).or_insert(0usize) += 1;
            }
        }
        for (label, buttons) in groups {
            let Some((parent, evidence)) = self.anchor(&label)? else {
                continue;
            };
            let anchor = format!("{label}[i0]");
            let Some(&width) = self.widths.get(&anchor) else {
                continue;
            };
            let Some((head, _)) = buttons.first() else {
                continue;
            };
            let first = format!("{head}[i0]");
            let accepted: Option<Vec<_>> = buttons
                .into_iter()
                .map(|(name, args)| {
                    let path = format!("{name}[i0]");
                    if counts[&name] != 1
                        || self.state.present.contains(&path)
                        || self.owners.get(&path).map(String::as_str) != Some("Control")
                        || self.widths.get(&path) != Some(&width)
                        || !self.registry.broadcast_owner(
                            &name,
                            &parent,
                            "c_triggerControlTypeButton",
                            &self.state.startup,
                            &self.state.excluded,
                            false,
                        )
                    {
                        return None;
                    }
                    let route = routes.attached(&name, self.uses.get(&name)?)?;
                    Some((path, name, args, route))
                })
                .collect();
            let Some(entries) = accepted else { continue };
            notes.extend(evidence);
            for (path, name, args, (callback, trigger, local)) in entries {
                let recipe = shared_factory::emit(
                    &path,
                    "Control",
                    Constructor {
                        name: "libNtve_gf_CreateDialogItemButton".into(),
                        args,
                        setters: vec![],
                    },
                    Some(Parent::Attached {
                        path: &parent,
                        first: &first,
                    }),
                );
                let object = Object {
                    kind: "Control".into(),
                    width,
                    body: recipe.body,
                    shared: Shared {
                        stock: Stock::Button,
                        owner: true,
                        factory: Some(Factory {
                            release: true,
                            dependency: recipe.guard,
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                };
                let mut step = object.emit(&path)?;
                step["anchor"] = Value::String(anchor.clone());
                step["parent"] = Value::String(parent.clone());
                output.push(step);
                let reference = if local.is_empty() { "-" } else { &local };
                notes.extend([
                    format!(
                        "SharedFactory\tControl\t{path}\t{parent}\t{}",
                        recipe.function
                    ),
                    format!("SharedOwnerCheck\tControl\t{path}\t{parent}"),
                    format!("AttachedButton50\tControl\t{path}\t{parent}\t{anchor}\t{reference}"),
                    format!("SharedButton49\tControl\t{path}\t{parent}\t{callback}\t{trigger}"),
                ]);
                if !local.is_empty() {
                    notes.push(format!("LocalClick49\tControl\t{path}\t{trigger}\t{callback}\t{name}[EventPlayer()]\t1\t{local}"));
                }
            }
        }
        Ok(output)
    }
}

#[test]
fn anchor_requires_a_single_publication_outside_parent_replay() {
    use serde_json::json;
    use ums_galaxy::transfer::registry::Inventory;
    let valid = |duplicate: bool, at: usize| {
        let mut inventory = Inventory {
            sites: vec![
                ("label[]".into(), "Control".into(), "#1".into()),
                ("win".into(), "Dialog".into(), "#1".into()),
            ],
            native: vec![(0, LABEL.into())],
            registrations: vec![("label[]".into(), "Control".into(), at + 3)],
            ..Default::default()
        };
        if duplicate {
            inventory
                .registrations
                .push(("label[]".into(), "Control".into(), at + 6));
        }
        let registry = inventory.compile().unwrap();
        let tree = json!({"split_children":{"win":["Create();",1,15]},"dialogs":{"win":"Create();"},
            "widgets":{"rawControls":[[0,LABEL,["i"],at]],"controlEffects":[["label[]",["libNtve_gf_CreateDialogItemLabel"],[],[],[],[]]]}});
        Group {
            tree: &tree,
            owners: &Owners::new(),
            registry: &registry,
            state: &State::default(),
            uses: &Uses::new(),
            widths: &HashMap::new(),
        }
        .anchor("label")
        .unwrap()
        .is_some()
    };
    assert!(valid(false, 25));
    assert!(!valid(true, 25));
    assert!(!valid(false, 5));
}
