//! Normalize Recovery's dialog-builder projection once. Keep object order
//! for constructor and layer replay, even across library boundaries.
use super::policy::Field;
use crate::transfer::{Names, Routes};
use serde_json::{Map, Value};
mod seat_exit;

pub fn retained(code: &str, ranges: &[(usize, usize)]) -> bool {
    let [(start, end)] = ranges else { return false };
    if start > end || *end > code.chars().count() {
        return false;
    }
    let body = galaxy!("RetainDialog")
        .trim()
        .strip_prefix("void ")
        .unwrap();
    code.chars().skip(*start).take(end - start).eq(body.chars())
}

fn take(map: &mut Map<String, Value>, key: &str) -> Result<Map<String, Value>, String> {
    match map.shift_remove(key) {
        None => Ok(Map::new()),
        Some(Value::Object(items)) => Ok(items),
        _ => Err(format!("Invalid Recovery dialog section {key}")),
    }
}

pub struct Preset {
    pub helper: String,
    pub members: Vec<String>,
    pub links: Vec<[String; 2]>,
}
impl Preset {
    pub fn from_value(row: &Value) -> Result<Self, String> {
        let (helper, members, links) = serde_json::from_value(row.clone())
            .map_err(|e| format!("Invalid dialog preset: {e}"))?;
        Ok(Self {
            helper,
            members,
            links,
        })
    }
    fn imported(&self, owner: &str, names: &Names) -> bool {
        names.contains(&self.helper)
            || std::iter::once(owner)
                .chain(self.members.iter().map(String::as_str))
                .any(|path| names.contains(path.split('.').next().unwrap()))
    }
    pub fn note(&self, owner: &str) -> String {
        let links = if self.links.is_empty() {
            "-".to_owned()
        } else {
            self.links
                .iter()
                .map(|[a, b]| format!("{a}>{b}"))
                .collect::<Vec<_>>()
                .join(",")
        };
        format!(
            "WindowPreset\t{owner}\t{}\t{}\t{links}",
            self.helper,
            self.members.join(",")
        )
    }
}

pub fn normalize(json: &str, imports: &Names, hide: bool, scroll: bool) -> Result<String, String> {
    let mut result: Map<String, Value> = serde_json::from_str(json)
        .map_err(|e| format!("Invalid Recovery dialog projection: {e}"))?;
    let mut dialogs = take(&mut result, "dialogs")?;
    let mut children = take(&mut result, "children")?;
    let mut inputs = take(&mut result, "windowInputs")?;
    let mut presets = take(&mut result, "presets")?;
    for (owner, row) in &presets {
        let preset = Preset::from_value(row)?;
        if preset.imported(owner, imports) {
            dialogs.shift_remove(owner);
            for child in preset.members {
                children.shift_remove(&child);
            }
        }
    }
    inputs.retain(|name, _| dialogs.contains_key(name));
    presets.retain(|name, _| dialogs.contains_key(name));
    let mut retained = take(&mut result, "retainedWindows")?;
    retained.retain(|name, row| seat_exit::resolve(name, row, imports, &dialogs, &children));
    let mut safe = Map::new();
    if !imports.contains("c_invalidDialogId") {
        // A presence-only row never calls the optional hide helper.
        for (name, row) in &retained {
            if row
                .as_array()
                .is_some_and(|v| v.len() == 4 && v[3] == "presence")
            {
                safe.insert(name.clone(), row.clone());
            }
        }
    }
    if hide {
        safe.extend(
            retained
                .into_iter()
                .filter(|(_, row)| row.as_array().is_some_and(|v| v.len() == 3)),
        );
    }
    // A standalone label recipe has an empty caption. Install it only when
    // the owner survived the cross-library checks and its journal covers
    // the complete family. Otherwise retain the original live-only route.
    let pending = take(&mut result, "journalLabels")?;
    let mut families = std::collections::BTreeMap::<&str, Names>::new();
    for (child, recipe) in &pending {
        let owner = recipe[0].as_str().ok_or("Missing journal label owner")?;
        families.entry(owner).or_default().insert(child.clone());
    }
    for (owner, mut labels) in families {
        let Some(row) = safe.get(owner) else {
            continue;
        };
        let members = row[2].as_array().ok_or("Missing retained members")?;
        let mut seen = Names::new();
        let complete = dialogs.contains_key(owner)
            && !imports.contains(owner)
            && !imports.contains("c_invalidDialogControlId")
            && members.iter().all(|member| {
                member.as_str().is_some_and(|id| {
                    seen.insert(id.to_owned())
                        && !imports.contains(id)
                        && match children.get(id) {
                            Some(recipe) => recipe[0] == owner,
                            None => labels.remove(id),
                        }
                })
            });
        if !complete || !labels.is_empty() {
            safe.shift_remove(owner);
        }
    }
    children.extend(pending.into_iter().filter(|(_, recipe)| {
        recipe[0]
            .as_str()
            .is_some_and(|owner| safe.contains_key(owner))
    }));
    let mut conditional = take(&mut result, "conditionalWindows")?;
    if hide && scroll {
        conditional.extend(take(&mut result, "scrollWindows")?);
    }
    let mut seats = result
        .shift_remove("playerImages")
        .unwrap_or(Value::Array(vec![]));
    if let Some(Value::Array(history)) = result.shift_remove("playerHistory") {
        let rows = seats.as_array_mut().ok_or("Malformed player image list")?;
        for mut entry in history {
            entry
                .as_array_mut()
                .ok_or("Invalid player image history")?
                .push("history".into());
            rows.push(entry);
        }
    }
    let mut output = Map::new();
    for (key, section) in [
        ("dialogs", dialogs),
        ("children", children),
        ("inputs", inputs),
        ("presets", presets),
        ("retained", safe),
        ("conditional", conditional),
    ] {
        output.insert(key.into(), Value::Object(section));
    }
    output.insert("seat_candidates".into(), seats);
    for (key, source) in [
        ("flag_controls", "flagControls"),
        ("flag_panels", "flagPanels"),
        ("staged_images", "stagedImages"),
        ("slots", "startupSlots"),
        ("copies", "copiedControls"),
        ("split_children", "splitChildren"),
        ("closed_windows", "closedWindows"),
        ("selector_windows", "selectorWindows"),
        ("art_windows", "artPrivate"),
        ("private", "privateDialogs"),
    ] {
        let section = take(&mut result, source)?;
        output.insert(key.into(), Value::Object(section));
    }
    let panels = result
        .shift_remove("localPanels")
        .unwrap_or(Value::Array(vec![]));
    output.insert("local_panels".into(), panels);
    serde_json::to_string(&output).map_err(|e| e.to_string())
}

pub struct Layout {
    kinds: Routes,
    pub blocked: Names,
    pub parents: Routes,
    pub builders: Names,
}
impl Layout {
    pub fn new(fields: &[Field], blocked: Names, parents: Routes, builders: Names) -> Self {
        let kinds = fields
            .iter()
            .filter(|row| row.axes.is_empty())
            .map(|row| (row.path.clone(), row.kind.clone()))
            .collect();
        Self {
            kinds,
            blocked,
            parents,
            builders,
        }
    }

    pub fn accepts(&self, name: &str, preset: &Preset) -> bool {
        let allowed = |path: &str, kind: &str| {
            !self.blocked.contains(path) && self.kinds.get(path).is_some_and(|v| v == kind)
        };
        self.builders.contains(name)
            && allowed(name, "Dialog")
            && preset.members.iter().all(|child| {
                allowed(child, "Control")
                    && self.parents.get(child).is_some_and(|parent| parent == name)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imports_block_only_the_affected_family() {
        let input = r#"{
            "dialogs":{"z":"BuildZ();","lib.box":"BuildLib();","a":"BuildA();"},
            "children":{"title":["lib.box","Caption();"]},
            "windowInputs":{"lib.box":["build"],"z":["build_z"]},
            "presets":{"lib.box":["preset",["title"],[]]},
            "retainedWindows":{"empty":[1,2,3,"presence"],"hidden":[1,2,3]},
            "playerImages":[[1]],"playerHistory":[[2]]
        }"#;
        let result = normalize(input, &Names::from(["lib".into()]), false, false).unwrap();
        let data: Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            data["dialogs"]
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            ["z", "a"]
        );
        for section in ["presets", "children"] {
            assert!(data[section].as_object().unwrap().is_empty());
        }
        assert!(data["inputs"].get("lib.box").is_none());
        assert_eq!(data["seat_candidates"][1][1], "history");
        assert!(data["retained"].get("empty").is_some());
        assert!(data["retained"].get("hidden").is_none());
    }
    #[test]
    fn retain_requires_one_matching_definition() {
        let code = galaxy!("RetainDialog");
        let body = code.trim().strip_prefix("void ").unwrap();
        let range = (5, 5 + body.chars().count());
        assert!(retained(code, &[range]));
        assert!(!retained(code, &[range, range]));
        assert!(!retained(code, &[(5, usize::MAX)]));
    }
}
