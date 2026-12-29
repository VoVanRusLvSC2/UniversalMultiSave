//! Startup controls are keyed by declaration, not by the transient IDs of
//! their dialog and children. The Recovery tree supplies the constructors.
//! Only the final field layout can attest to the storage and trigger owner.
use super::policy::Field;
use crate::{
    keys::binding_key,
    transfer::{Names, Routes},
};
use std::collections::{BTreeMap, HashMap, HashSet};

pub type Slots = Vec<(String, String)>;
pub type Groups = BTreeMap<String, Slots>;

pub struct Panel {
    pub trigger: String,
    pub callback: String,
    pub local: String,
    pub base: String,
    pub slot: String,
    pub kind: String,
    pub groups: Groups,
}
pub struct Producer {
    pub trigger: String,
    pub callback: String,
    pub slots: Slots,
}
pub struct Host {
    pub owner: usize,
    pub trigger: String,
    pub local: String,
    pub child: String,
    pub kind: String,
    pub key: String,
}
pub struct Array {
    pub field: String,
    pub callback: String,
    pub slots: Slots,
    pub parent: Option<String>,
    pub width: usize,
    pub verdict: usize,
}

#[derive(Default)]
pub struct Candidates {
    pub initializers: Routes,
    pub imports: Names,
    pub workers: Vec<String>,
    pub panels: Vec<Panel>,
    pub producers: BTreeMap<String, Producer>,
}

#[derive(Default)]
pub struct Plan {
    pub hosts: Vec<Host>,
    pub arrays: Vec<Array>,
}

fn index(text: &str, width: usize) -> Option<usize> {
    let n: usize = text.parse().ok()?;
    (n < width && n.to_string() == text).then_some(n)
}

#[derive(Default)]
struct Storage<'a> {
    widths: HashMap<&'a str, Option<usize>>,
    verdicts: HashMap<&'a str, Option<usize>>,
}
fn unique<'a>(map: &mut HashMap<&'a str, Option<usize>>, name: &'a str, n: usize) {
    map.entry(name).and_modify(|v| *v = None).or_insert(Some(n));
}
impl<'a> Storage<'a> {
    fn collect(fields: &'a [Field], report: &'a [String]) -> Self {
        let mut result = Self::default();
        for row in fields.iter().filter(|row| row.kind == "Control") {
            let ([(axis, bound)], Some(name)) =
                (row.axes.as_slice(), row.path.strip_suffix("[i0]"))
            else {
                continue;
            };
            if axis == "i0" && bound.bytes().all(|b| b.is_ascii_digit()) {
                if let Ok(width) = bound.parse() {
                    unique(&mut result.widths, name, width);
                }
            }
        }
        // Keep the original row index. Replacing a different Partial of the
        // same declaration would consume evidence belonging to another pass.
        for (i, line) in report.iter().enumerate() {
            if let Some(name) = line
                .strip_prefix("Partial\tControl\t")
                .and_then(|row| row.strip_suffix("[i0]\tExisting control"))
            {
                unique(&mut result.verdicts, name, i);
            }
        }
        result
    }
    fn lookup(&self, name: &str) -> Option<(usize, usize)> {
        Some((
            self.widths.get(name).copied().flatten()?,
            self.verdicts.get(name).copied().flatten()?,
        ))
    }
    fn certify(&self, name: &str, slots: &Slots, imports: &Names) -> Option<(usize, usize)> {
        let (width, verdict) = self.lookup(name)?;
        if width > 64
            || !(1..=32).contains(&slots.len())
            || imports.contains(name)
            || !name
                .as_bytes()
                .first()
                .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
            || !name.chars().all(|c| c == '_' || c.is_alphanumeric())
        {
            return None;
        }
        let mut seen = HashSet::new();
        for (slot, kind) in slots {
            if !seen.insert(index(slot, width)?)
                || !kind.starts_with("c_triggerControlType")
                || !kind.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric())
            {
                return None;
            }
        }
        Some((width, verdict))
    }
}

impl Candidates {
    pub fn plan(self, fields: &[Field], report: &[String]) -> Plan {
        let mut result = Plan::default();
        let Self {
            initializers,
            imports,
            workers,
            panels,
            producers,
        } = self;
        let foreign = |name: &&str| imports.contains(*name);
        if [
            "DialogDestroy",
            "DialogControlDestroy",
            "DialogDestroyAll",
            "DialogControlDestroyAll",
        ]
        .iter()
        .any(foreign)
        {
            return result;
        }
        let allow_arrays = ![
            "DialogControlGetDialog",
            "EventDialogControl",
            "DialogControlLastCreated",
            "DialogLastCreated",
        ]
        .iter()
        .any(foreign);
        let mut owners = HashMap::new();
        for (i, name) in workers.iter().enumerate() {
            unique(&mut owners, name, i);
        }
        let storage = Storage::collect(fields, report);
        let mut claimed = HashSet::new();
        let mut conflicts = HashSet::new();
        for field in producers
            .keys()
            .chain(panels.iter().flat_map(|p| p.groups.keys()))
        {
            if !claimed.insert(field) {
                conflicts.insert(field.clone());
            }
        }
        let mut arrays = BTreeMap::new();
        for panel in panels {
            let Panel {
                trigger,
                callback,
                local,
                base,
                slot,
                kind,
                groups,
            } = panel;
            let Some(Some(&owner)) = owners.get(trigger.as_str()).map(Option::as_ref) else {
                continue;
            };
            let Some((width, _)) = storage.lookup(&base) else {
                continue;
            };
            if initializers.get(&trigger) != Some(&callback)
                || imports.contains(&base)
                || index(&slot, width).is_none()
            {
                continue;
            }
            let child = format!("{base}[{slot}]");
            let key = binding_key(&child, "Dialog");
            // A stable child proves the local reference independently of
            // whether its entire choice menu is eligible for serialization.
            result.hosts.push(Host {
                owner,
                trigger,
                local,
                child: child.clone(),
                kind: kind.clone(),
                key,
            });
            if !allow_arrays
                || !groups
                    .get(&base)
                    .is_some_and(|slots| slots.iter().any(|(i, k)| i == &slot && k == &kind))
            {
                continue;
            }
            let verified: Option<Vec<_>> = groups
                .into_iter()
                .map(|(field, slots)| {
                    if conflicts.contains(&field) {
                        return None;
                    }
                    let (width, verdict) = storage.certify(&field, &slots, &imports)?;
                    Some((
                        field.clone(),
                        Array {
                            field,
                            callback: callback.clone(),
                            slots,
                            parent: Some(child.clone()),
                            width,
                            verdict,
                        },
                    ))
                })
                .collect();
            if let Some(all) = verified {
                arrays.extend(all)
            }
        }
        if allow_arrays {
            for (
                field,
                Producer {
                    trigger,
                    callback,
                    slots,
                },
            ) in producers
            {
                if conflicts.contains(&field) || initializers.get(&trigger) != Some(&callback) {
                    continue;
                }
                if let Some((width, verdict)) = storage.certify(&field, &slots, &imports) {
                    arrays.insert(
                        field.clone(),
                        Array {
                            field,
                            callback,
                            slots,
                            parent: None,
                            width,
                            verdict,
                        },
                    );
                }
            }
        }
        result.arrays = arrays.into_values().collect();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::startup_controls::emit;
    const BUTTON: &str = "c_triggerControlTypeButton";
    const MENU: &str = "c_triggerControlTypeListBox";
    fn fixture() -> (Candidates, Vec<Field>, Vec<String>) {
        let groups = Groups::from([
            (
                "buttons".into(),
                vec![("2".into(), BUTTON.into()), ("0".into(), BUTTON.into())],
            ),
            ("choices".into(), vec![("1".into(), MENU.into())]),
        ]);
        let fields: Vec<_> = groups
            .keys()
            .map(|name| Field {
                path: format!("{name}[i0]"),
                kind: "Control".into(),
                axes: vec![("i0".into(), "3".into())],
            })
            .collect();
        let report = fields
            .iter()
            .map(|row| format!("Partial\tControl\t{}\tExisting control", row.path))
            .collect();
        let input = Candidates {
            initializers: Routes::from([("open".into(), "setup".into())]),
            workers: vec!["open".into()],
            panels: vec![Panel {
                trigger: "open".into(),
                callback: "setup".into(),
                local: "box".into(),
                base: "buttons".into(),
                slot: "2".into(),
                kind: BUTTON.into(),
                groups,
            }],
            ..Default::default()
        };
        (input, fields, report)
    }
    #[test]
    fn use_one_parent_for_every_array_and_guard_vacant_cells() {
        let (input, fields, report) = fixture();
        let plan = input.plan(&fields, &report);
        assert_eq!(plan.hosts.len(), 1);
        assert_eq!(plan.arrays.len(), 2);
        assert_eq!(plan.arrays[0].slots[0].0, "2");
        assert!(plan
            .arrays
            .iter()
            .all(|row| row.parent.as_deref() == Some("buttons[2]")));
        let output = emit(&plan, &["8".into()]);
        let code = output.lines.join("\n");
        assert!(code.contains("buttons[1]!=c_invalidDialogControlId"));
        assert!(code.contains("buttons[2]==buttons[0]"));
        assert!(code.contains("choices[1],buttons[2],c_triggerControlTypeListBox"));
        assert_eq!(output.verdicts.len(), 2);
        assert_eq!(
            output
                .notes
                .iter()
                .filter(|n| n.starts_with("ChoiceRows"))
                .count(),
            1
        );
    }
    #[test]
    fn never_certify_a_subset_of_a_menu() {
        for problem in [
            "overflow",
            "negative",
            "alias",
            "duplicate",
            "external",
            "owner",
            "import",
            "collision",
        ] {
            let (mut input, fields, mut report) = fixture();
            let choices = input.panels[0].groups.get_mut("choices").unwrap();
            match problem {
                "overflow" => choices[0].0 = "3".into(),
                "negative" => choices[0].0 = "-1".into(),
                "alias" => choices[0].0 = "01".into(),
                "duplicate" => report.push(report[1].clone()),
                "external" => {
                    input.imports.insert("choices".into());
                }
                "owner" => input.workers.push("open".into()),
                "import" => {
                    input.imports.insert("DialogDestroyAll".into());
                }
                _ => {
                    input.producers.insert(
                        "choices".into(),
                        Producer {
                            trigger: "open".into(),
                            callback: "setup".into(),
                            slots: choices.clone(),
                        },
                    );
                }
            }
            let plan = input.plan(&fields, &report);
            assert!(plan.arrays.is_empty(), "{problem}");
            assert_eq!(
                plan.hosts.is_empty(),
                matches!(problem, "owner" | "import"),
                "{problem}"
            );
        }
    }
}
