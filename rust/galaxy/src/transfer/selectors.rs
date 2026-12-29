//! Resolve click-only arrays as a family. A stored slot encodes one
//! verified button owner, never the transient engine handle.
use super::{profiles, projection::Effects, staged, Axes, Names, Routes};
use crate::{keys::binding_key, templates::render};
use std::collections::{BTreeMap, HashMap, HashSet};

pub mod windows;
pub type Tests = Vec<(String, String)>;
pub type Evidence = (String, Vec<String>, Tests);
pub type Builder = (String, String, String);
pub type Plan = (Axes, Vec<String>);
pub type Fields = HashMap<String, (String, Axes)>;
pub type Changes = (
    Vec<(usize, String)>,
    Vec<String>,
    BTreeMap<String, Plan>,
    HashMap<String, Builder>,
);
pub type Emitted = (Vec<String>, Vec<String>, Vec<String>);
pub const BUTTON: &str = "c_triggerControlTypeButton";

/// Recovery erases indices, but preserves the entire owning record.
pub fn shape(path: &str) -> String {
    let mut result = String::new();
    let mut tail = path;
    while let Some((head, rest)) = tail.split_once('[') {
        let Some((_, suffix)) = rest.split_once(']') else {
            break;
        };
        result.push_str(head);
        result.push_str("[]");
        tail = suffix;
    }
    result.push_str(tail);
    result
}

pub fn valid_layout(path: &str, dims: &Axes, targets: &[String]) -> bool {
    if dims.is_empty()
        || targets.is_empty()
        || targets.len() > 64
        || targets.iter().collect::<HashSet<_>>().len() != targets.len()
    {
        return false;
    }
    let mut cells = 1usize;
    let mut tail = path;
    for (n, (axis, size)) in dims.iter().enumerate() {
        let Ok(width) = size.parse::<usize>() else {
            return false;
        };
        let Some((_, rest)) = tail.split_once('[') else {
            return false;
        };
        let Some(suffix) = rest.strip_prefix(axis).and_then(|r| r.strip_prefix(']')) else {
            return false;
        };
        if *axis != format!("i{n}")
            || width == 0
            || width > 4096 / cells
            || !size.bytes().all(|b| b.is_ascii_digit())
        {
            return false;
        }
        cells *= width;
        tail = suffix;
    }
    !tail.contains('[')
}

pub struct Inputs {
    pub controls: Fields,
    pub reconstructed: Names,
    pub includes: Names,
    pub parents: Routes,
    pub triggers: Routes,
    pub edges: Vec<staged::Edge>,
    pub builders: Vec<(String, String, String, Effects)>,
}
impl Inputs {
    pub fn bind(&self, rows: &[String], arrays: Vec<Evidence>) -> Changes {
        let mut events = HashMap::new();
        let mut positions = HashSet::new();
        let mut pending = HashMap::new();
        for (i, row) in rows.iter().enumerate() {
            let parts: Vec<_> = row.split('\t').collect();
            match parts.as_slice() {
                ["ChildClick49", "Control", path, handle, callback, ..] => {
                    let h = events.entry((*path, *callback)).or_insert(*handle);
                    if *h != *handle {
                        *h = ""
                    }
                }
                ["StockPosition", "Control", path, ..] => {
                    positions.insert(*path);
                }
                ["Partial", "Control", path, ..] => {
                    pending.insert(*path, i);
                }
                _ => {}
            }
        }
        let mut edits = Vec::new();
        let mut records = Vec::new();
        let mut selectors = BTreeMap::new();
        let mut children = HashMap::new();
        let reserved = |key: &str| {
            self.includes.contains(key)
                || matches!(
                    key,
                    "phase" | "ref" | "slot" | "key" | "value" | "issue" | "p"
                )
        };
        for (name, targets, tests) in arrays {
            let Some((path, dims)) = self.controls.get(&name) else {
                continue;
            };
            let Some(&slot) = pending.get(path.as_str()) else {
                continue;
            };
            if !rows[slot].ends_with("\tExisting control")
                || targets.contains(path)
                || !valid_layout(path, dims, &targets)
                || tests.is_empty()
                || reserved(name.split('[').next().unwrap_or_default())
                || targets.iter().any(|target| {
                    reserved(target)
                        || !positions.contains(target.as_str())
                        || !pending.contains_key(target.as_str())
                        || !self.reconstructed.contains(target)
                        || self.parents.get(target).is_none_or(|p| reserved(p))
                })
            {
                continue;
            }
            // All comparisons in a callback must refer to the same trigger.
            let handle = |field: &str, callback: &str| {
                events
                    .get(&(field, callback))
                    .copied()
                    .filter(|h| !h.is_empty())
            };
            if tests.iter().any(|(callback, expr)| {
                let first = handle(&targets[0], callback);
                first.is_none()
                    || targets
                        .iter()
                        .any(|target| handle(target, callback) != first)
                    || shape(expr) != name
            }) {
                continue;
            }
            let mut candidates = Vec::new();
            for (i, (callback, parent, child, ops)) in self.builders.iter().enumerate() {
                if !targets.contains(child)
                    || ops.escapes != [format!("selector:{name}")]
                    || ops.makers != [staged::BUTTON]
                    || ops.events.iter().any(|cb| handle(child, cb).is_none())
                {
                    continue;
                }
                let covered = profiles::covered("Button", &ops.makers, &ops.baseline);
                if ops.writes.iter().all(|w| covered.contains(w)) {
                    candidates.push((
                        i,
                        callback.clone(),
                        parent.clone(),
                        child.clone(),
                        ops.makers.clone(),
                    ));
                }
            }
            if candidates.len() != targets.len() {
                continue;
            }
            let routes = staged::select(
                candidates,
                self.edges.clone(),
                &self.parents,
                &self.triggers,
                Names::new(),
            );
            if routes.len() != targets.len() {
                continue;
            }
            let sizes = dims
                .iter()
                .map(|(_, n)| n.as_str())
                .collect::<Vec<_>>()
                .join(",");
            edits.push((slot,format!("Supported\tControl\t{path}\tClick selector. Rebind checked scalar owners after layout.")));
            pending.remove(path.as_str());
            records.push(format!(
                "SelectorArray49\tControl\t{path}\t{}\t{sizes}",
                targets.join(",")
            ));
            let mut frequencies = BTreeMap::new();
            for test in tests {
                *frequencies.entry(test).or_insert(0usize) += 1;
            }
            for ((callback, expr), count) in frequencies {
                let trigger = events[&(targets[0].as_str(), callback.as_str())];
                records.push(format!(
                    "SelectorClick49\tControl\t{path}\t{trigger}\t{callback}\t{expr}\t{count}"
                ));
            }
            for (i, native, (parent, trigger, owner, step, maker)) in routes {
                let (_, _, child, ops) = &self.builders[i];
                let writes = if ops.writes.is_empty() {
                    "constructor".into()
                } else {
                    ops.writes.join(",")
                };
                edits.push((pending[child.as_str()],format!("Supported\tControl\t{child}\tBuilder stock control. Selector rebound. Fade interpolation approximate. Staged worker verified.")));
                pending.remove(child.as_str());
                records.push(format!("StagedChild49\tControl\t{child}\t{parent}\t{trigger}\t{owner}\t{step}\t{maker}"));
                records.push(format!(
                    "BuilderControl49\tControl\t{child}\t{parent}\t{native}\tChild\t{writes}"
                ));
                records.extend(
                    ops.events
                        .iter()
                        .map(|cb| format!("BuilderEvent49\tControl\t{child}\t{cb}")),
                );
                children.insert(child.clone(), (native, parent, "Child".into()));
            }
            selectors.insert(path.clone(), (dims.clone(), targets));
        }
        (edits, records, selectors, children)
    }
}

pub fn recipe(path: &str, dims: &Axes, targets: &[String]) -> Result<String, String> {
    if !valid_layout(path, dims, targets) {
        return Err(format!("Invalid selector layout {path}"));
    }
    let key = binding_key(path, "Control");
    let mut encode = Vec::new();
    let mut decode = Vec::new();
    for (i, target) in targets.iter().enumerate() {
        let slot = i + 3;
        let identity = binding_key(target, "Control");
        encode.push(format!(
            "if (value>0 && value=={target}) {{ if (slot!=0) {{ return false; }} slot={slot}; }}"
        ));
        decode.push(format!(r#"else if (slot=={slot}) {{ if (UMS_LoadInt("{identity}Child")!=2) {{ return false; }} if (phase==2) {{ value={target}; if (value<=0) {{ return false; }} }} }}"#));
    }
    let indices: Vec<_> = dims.iter().map(|(i, _)| i.as_str()).collect();
    let declarations: Vec<_> = indices.iter().map(|i| format!("int {i}")).collect();
    let start = dims
        .iter()
        .map(|(i, n)| format!("{i}=0; while ({i}<{n}) {{"))
        .collect::<Vec<_>>()
        .join(" ");
    let end = indices
        .iter()
        .rev()
        .map(|i| format!("{i}+=1; }}"))
        .collect::<Vec<_>>()
        .join(" ");
    let address = indices.iter().fold(format!("\"{key}\""), |s, i| {
        format!(r#"{s}+"_"+IntToString({i})"#)
    });
    Ok(render(
        galaxy!("SelectorArray49"),
        &[
            ("key", &key),
            ("field", path),
            ("parameters", &declarations.join(",")),
            ("indices", &indices.join(",")),
            (
                "declarations",
                &format!("{};", declarations.join(";\n    ")),
            ),
            ("start", &start),
            ("end", &end),
            ("address", &address),
            ("encode", &encode.join("\n        ")),
            ("decode", &decode.join("\n        ")),
        ],
    )
    .replace("\r\n", "\n"))
}

pub fn emit(plans: BTreeMap<String, Plan>) -> Result<Emitted, String> {
    let mut out = Emitted::default();
    for (path, (dims, targets)) in plans {
        let key = binding_key(&path, "Control");
        out.0.push(recipe(&path, &dims, &targets)?);
        out.1.push(format!(
            "    if (!UMSF49_Selector{key}(1)) {{ return false; }}"
        ));
        out.2.push(format!(
            "    if (!UMSF49_Selector{key}(2)) {{ return false; }}"
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selector_and_every_owner_are_admitted_together() {
        let targets = vec![String::from("first"), String::from("second")];
        let mut input = Inputs {
            controls: HashMap::from([(
                "pick[]".into(),
                ("pick[i0]".into(), vec![("i0".into(), "2".into())]),
            )]),
            reconstructed: targets.iter().cloned().collect(),
            includes: Names::new(),
            parents: targets.iter().map(|t| (t.clone(), "host".into())).collect(),
            triggers: Routes::from([("gt".into(), "Create".into())]),
            edges: vec![],
            builders: vec![],
        };
        let mut rows = vec![String::from("Partial\tControl\tpick[i0]\tExisting control")];
        for (i, t) in targets.iter().enumerate() {
            input.builders.push((
                "Create".into(),
                "host".into(),
                t.clone(),
                Effects {
                    makers: vec![staged::BUTTON.into()],
                    escapes: vec!["selector:pick[]".into()],
                    events: vec!["Observe".into()],
                    ..Effects::default()
                },
            ));
            input
                .edges
                .push((t.clone(), "1".into(), "gt".into(), (i + 3).to_string()));
            rows.extend([
                format!("Partial\tControl\t{t}\tExisting control"),
                format!("StockPosition\tControl\t{t}\tCenter"),
                format!("ChildClick49\tControl\t{t}\tlistener\tObserve\t{t}\t1"),
            ]);
        }
        let bind = |input: &Inputs, rows: &[String]| {
            input.bind(
                rows,
                vec![(
                    "pick[]".into(),
                    targets.clone(),
                    vec![("Observe".into(), "pick[EventPlayer()]".into())],
                )],
            )
        };
        let (edits, _, selectors, children) = bind(&input, &rows);
        assert_eq!(edits.len(), 3);
        assert_eq!(selectors["pick[i0]"].1, targets);
        assert_eq!(children.len(), 2);
        let empty =
            |input: &Inputs, rows: &[String]| assert_eq!(bind(input, rows), Changes::default());
        empty(&input, &rows[..rows.len() - 1]);
        rows.push("ChildClick49\tControl\tfirst\tother\tObserve\tfirst\t1".into());
        empty(&input, &rows);
        rows.pop();
        input.builders[1].3.escapes.push("untracked".into());
        empty(&input, &rows);
        input.builders[1].3.escapes.pop();
        input.edges.push(input.edges[0].clone());
        empty(&input, &rows);
        input.edges.truncate(1);
        empty(&input, &rows);
    }

    #[test]
    fn selector_dimensions_follow_field_axes_and_bound_the_product() {
        let owners = vec!["button".into()];
        let path = "choices[i0].button[i1]";
        let mut axes = vec![("i0".into(), "64".into()), ("i1".into(), "64".into())];
        assert!(valid_layout(path, &axes, &owners));
        assert!(!valid_layout("choices[i1].button[i0]", &axes, &owners));
        for n in ["0", "65", "+4", "18446744073709551615"] {
            axes[1].1 = n.into();
            assert!(!valid_layout(path, &axes, &owners));
        }
    }
}
