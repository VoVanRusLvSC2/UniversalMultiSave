//! Plan startup array journals from two Recovery trees. The first establishes
//! the author's declarations. Only the second supplies edit ranges.
use super::{
    owners::indexed,
    pair_history::valid_axis,
    publications::{Edits, Occupied},
    shape, Names,
};
use crate::{keys::binding_key, positions::Positions, source::ScalarText};
use std::collections::{BTreeMap, HashMap};

pub const PANEL: &str = "c_triggerControlTypePanel";
pub const IN_PANEL: &str = "DialogControlCreateInPanel";
pub type Sites = Vec<[String; 3]>;
pub type Plans = BTreeMap<String, (String, Sites, Vec<String>)>;
pub type Fields = BTreeMap<String, String>;
pub type Receipt = (String, String, String, String);
pub type History = BTreeMap<String, Vec<Receipt>>;
pub type Location = (String, String, String, String, usize, usize);

pub fn candidates(paths: Names, outside: &Names) -> Fields {
    let mut fields = Fields::new();
    let mut ambiguous = Names::new();
    for path in paths {
        if outside.contains(path.split(['.', '[']).next().unwrap()) {
            continue;
        }
        let declaration = shape(&path);
        if fields.insert(declaration.clone(), path).is_some() {
            ambiguous.insert(declaration);
        }
    }
    fields.retain(|name, _| !ambiguous.contains(name));
    fields
}

#[derive(Default)]
pub struct GridPlan {
    pub plans: Plans,
    pub history: History,
    pub edits: Edits,
    pub report: Vec<String>,
}

fn address(path: &str, target: &str) -> Option<String> {
    if shape(target) != shape(path) {
        return None;
    }
    let mut axes = vec![];
    for fragment in target.split('[').skip(1) {
        let (axis, _) = fragment.split_once(']')?;
        if !valid_axis(axis) && axis.parse::<u64>().ok()?.to_string() != axis {
            return None;
        }
        axes.push(axis.to_string());
    }
    Some(indexed(path, "Control", &axes))
}
pub fn prefix(path: &str, target: &str, owner: &str, panel: Option<&str>) -> Option<String> {
    let key = address(path, target)?;
    let parent = match panel {
        Some(p) => address(p, owner)?,
        None if owner.contains('[') => return None,
        None => format!("\"D{}\"", binding_key(owner, "Dialog")),
    };
    Some(format!(
        "UMSF50_GridClaim({key},{parent},{owner},{},",
        panel.is_some()
    ))
}

struct Site {
    identity: Receipt,
    span: (usize, usize),
}

type Groups = HashMap<String, Vec<Site>>;
fn group(sites: Vec<Location>, fields: &Fields) -> Groups {
    let mut result = Groups::new();
    for (callback, target, parent, maker, start, end) in sites {
        if let Some(path) = fields.get(&shape(&target)) {
            let op = maker.strip_prefix("UMSX_").unwrap_or(&maker).to_owned();
            result.entry(path.clone()).or_default().push(Site {
                identity: (callback, target, parent, op),
                span: (start, end),
            });
        }
    }
    for family in result.values_mut() {
        family.sort_by_key(|s| s.span);
    }
    result
}

impl GridPlan {
    pub fn from_ast(fields: &Fields, raw: Plans, outside: &Names) -> Self {
        let mut out = Self::default();
        for (name, (kind, mut sites, writes)) in raw {
            let Some(path) = fields.get(&name) else {
                continue;
            };
            if sites.is_empty()
                || sites
                    .iter()
                    .flatten()
                    .chain(&writes)
                    .any(|s| outside.contains(s))
            {
                continue;
            }
            sites.sort();
            out.plans.insert(path.clone(), (kind, sites, writes));
        }
        for (path, (kind, sites, writes)) in &out.plans {
            let details = serde_json::json!([sites, writes]);
            out.report.push(format!(
                "StartupGrid50\tControl\t{path}\t{kind}\t{}",
                super::ascii_json(&details)
            ));
        }
        out
    }
    pub fn publish(
        &mut self,
        lowered: &str,
        fields: &Fields,
        original: Vec<Location>,
        executable: Vec<Location>,
        occupied: Occupied,
    ) {
        let source = group(original, fields);
        let groups = group(executable, fields);
        let positions = Positions::new(lowered);
        let script = ScalarText::new(lowered);
        let length = lowered.chars().count();
        let mut order = self.plans.iter().collect::<Vec<_>>();
        order.sort_by_key(|(field, (kind, ..))| (kind != PANEL, *field));
        // A panel in another callback or another cell of the same array
        // cannot establish this child's owner. Keep its exact publication.
        let mut panels = HashMap::new();
        for (field, (kind, declarations, _)) in order {
            let (Some(entries), Some(authored)) = (groups.get(field), source.get(field)) else {
                continue;
            };
            let mut required = declarations
                .iter()
                .map(|[f, _, op]| (f, op))
                .collect::<Vec<_>>();
            let mut actual = entries
                .iter()
                .map(|s| (&s.identity.0, &s.identity.3))
                .collect::<Vec<_>>();
            required.sort();
            actual.sort();
            let identities = |group: &Vec<Site>| {
                let mut ids = group.iter().map(|s| s.identity.clone()).collect::<Vec<_>>();
                ids.sort();
                ids
            };
            if required != actual || identities(entries) != identities(authored) {
                continue;
            }
            let mut edits = Edits::new();
            let mut receipts = vec![];
            for Site {
                identity: (func, target, owner, maker),
                span: (start, end),
            } in entries
            {
                let lo = positions.scalar(*start);
                let hi = positions.scalar(*end);
                if lo >= hi
                    || hi > length
                    || occupied.contains(&lo)
                    || self.edits.contains_key(&lo)
                    || edits.contains_key(&lo)
                    || script.slice(lo, hi) != "DialogControlLastCreated()"
                {
                    break;
                }
                let panel = if maker == IN_PANEL {
                    let Some(parent) = fields.get(&shape(owner)) else {
                        break;
                    };
                    if panels.get(&(func, owner)).is_none_or(|at| at >= start) {
                        break;
                    }
                    Some(parent.as_str())
                } else {
                    None
                };
                let Some(code) = prefix(field, target, owner, panel) else {
                    break;
                };
                edits.insert(lo, (hi, code));
                receipts.push((
                    func.clone(),
                    target.clone(),
                    owner.clone(),
                    panel.unwrap_or("-").to_owned(),
                ));
            }
            if edits.len() != entries.len() {
                continue;
            }
            if kind == PANEL {
                for site in entries {
                    let (func, target, ..) = &site.identity;
                    panels.entry((func, target)).or_insert(site.span.0);
                }
            }
            receipts.sort();
            for (func, target, owner, panel) in &receipts {
                self.report.push(format!(
                    "GridPublication50\t{field}\t{func}\t{target}\t{owner}\t{panel}"
                ));
            }
            self.edits.extend(edits);
            self.history.insert(field.clone(), receipts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_axes_and_effectful_indices_cannot_publish() {
        let fields = candidates(
            Names::from(["a[i0]".into(), "a[0]".into(), "b[i0]".into()]),
            &Names::new(),
        );
        assert_eq!(fields, Fields::from([("b[]".into(), "b[i0]".into())]));
        for axis in ["i++", "choose()", "x + 1", ""] {
            assert!(prefix("b[i0]", &format!("b[{axis}]"), "parent", None).is_none());
        }
        assert!(prefix("b[i0]", "b[1]", "p[0]", Some("p[i0]")).is_some());
        assert!(prefix("b[i0]", "b[1]", "p[0]", Some("other[i0]")).is_none());
    }
}
