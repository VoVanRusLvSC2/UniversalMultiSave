//! Match anonymous editor fields to Recovery declarations by owner, member
//! order, type and array bounds. A generated spelling alone is not an ID.
pub mod document;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use ums_galaxy::storage::{self, Decl, Field, Schema};

static PRESETS: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../src/ums_scenario/catalog/gui_presets.json"
    ))
    .expect("invalid preset catalog")
});

pub type Shape = (String, Vec<String>, String);
pub type Variable = (String, bool, Option<String>, Shape);

pub type Bindings = HashMap<String, String>;
pub type Pins = (Vec<(usize, String)>, Bindings);

fn random(name: &str) -> bool {
    name.len() == 16 && name.bytes().all(|b| b.is_ascii_lowercase())
}

pub fn compatible(kind: &str, dims: &[Option<i64>], shape: &Shape, is_record: bool) -> bool {
    let (xml, sizes, preset) = shape;
    let xml = if xml == "preset" {
        PRESETS.get(preset).unwrap_or(xml)
    } else {
        xml
    };
    let matched = match xml.as_str() {
        "struct" => is_record,
        "preset" | "control" | "dialog" | "timerwindow" | "objective" | "ping" | "cutscene" => {
            kind == "int" || kind == xml
        }
        "userinstance" | "filepath" | "gamelink" => kind == "string" || kind == xml,
        _ => kind == xml,
    };
    matched
        && dims.len() == sizes.len()
        && dims.iter().zip(sizes).all(|(dim, max)| {
            // The editor stores an inclusive maximum, Galaxy stores the count.
            !max.is_empty()
                && max.bytes().all(|b| b.is_ascii_digit())
                && dim.is_some()
                && max.parse::<i64>().ok().and_then(|n| n.checked_add(1)) == *dim
        })
}

fn same_layout(left: &[Decl], right: &[Decl]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|((a, t, d), (b, u, e))| {
            t == u
                && d == e
                && (a == b
                    || [a, b]
                        .iter()
                        .all(|n| n.strip_prefix("lv_").is_some_and(random)))
        })
}

pub fn pin(
    schema: &Schema,
    reference: Option<&Schema>,
    nodes: &[Vec<String>],
    variables: &[Variable],
) -> Result<Pins, String> {
    let (roots, records, aliases) = schema;
    let structures: Vec<_> = records
        .iter()
        .filter(|(k, _)| k.starts_with("gs_"))
        .collect();
    if structures.len() != nodes.len() {
        return Ok(Pins::default());
    }
    let mut ids = HashMap::new();
    for (i, (id, ..)) in variables.iter().enumerate() {
        if !id.is_empty() {
            ids.entry(id)
                .and_modify(|slot| *slot = None)
                .or_insert(Some(i));
        }
    }
    let kinds: HashSet<_> = structures.iter().map(|(key, _)| key).collect();
    if kinds.len() != structures.len() {
        return Ok(Pins::default());
    }
    let mut claims = HashMap::new();
    for id in nodes.iter().flatten() {
        *claims.entry(id).or_insert(0usize) += 1;
    }
    let mut edits = vec![];
    let mut pins = HashMap::new();
    for ((record, fields), refs) in structures.into_iter().zip(nodes) {
        let Some(members) = refs
            .iter()
            .map(|id| ids.get(id).copied().flatten().filter(|_| claims[id] == 1))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let members: Vec<_> = members.into_iter().filter(|&i| !variables[i].1).collect();
        if fields.len() != members.len()
            || !fields.iter().zip(&members).all(|((name, t, d), &i)| {
                name.starts_with("lv_") && compatible(t, d, &variables[i].3, kinds.contains(t))
            })
        {
            continue;
        }
        if let Some((_, others, _)) = reference {
            let mut candidates = others.iter().filter(|(name, _)| name == record);
            if !candidates
                .next()
                .is_some_and(|(_, other)| same_layout(fields, other))
                || candidates.next().is_some()
            {
                continue;
            }
        }
        let mut distinct = HashSet::new();
        if !fields.iter().all(|(name, ..)| distinct.insert(name)) {
            continue;
        }
        for ((name, ..), i) in fields.iter().zip(members) {
            let label = &name[3..];
            if !random(label) {
                continue;
            }
            let (id, _, identifier, _) = &variables[i];
            match identifier {
                None => edits.push((i, label.to_string())),
                Some(value) if value != label => continue,
                _ => {}
            }
            pins.insert((record.as_str(), name.as_str()), id);
        }
    }
    if pins.is_empty() {
        return Ok((edits, Bindings::new()));
    }
    let mut accepted = Bindings::new();
    let mut types = HashMap::new();
    for root in roots {
        let (name, kind, dims) = root;
        if !name.starts_with("gv_") || dims.iter().any(Option::is_none) {
            continue;
        }
        if let Some((other, ..)) = reference {
            let mut matches = other.iter().filter(|d| d.0 == *name);
            if matches.next() != Some(root) || matches.next().is_some() {
                continue;
            }
        }
        types
            .entry(name.as_str())
            .and_modify(|k| *k = None)
            .or_insert(Some(kind.as_str()));
    }
    for (path, ..) in storage::expand(roots, records, aliases)? {
        let Some((base, member)) = path.split_once('.') else {
            continue;
        };
        if member.contains('.') {
            continue;
        }
        let Some(Some(kind)) = types.get(unindexed(base)) else {
            continue;
        };
        if let Some(&id) = pins.get(&(*kind, unindexed(member))) {
            accepted.insert(path, id.clone());
        }
    }
    // The reference export may still disagree on the owning global or an
    // outer array bound. Do not write an identifier on that rejected path.
    if reference.is_some() {
        let verified: HashSet<_> = accepted.values().collect();
        edits.retain(|(index, _)| verified.contains(&variables[*index].0));
    }
    Ok((edits, accepted))
}

fn unindexed(name: &str) -> &str {
    name.split('[').next().unwrap_or_default()
}

pub type Object = (String, String, Option<String>, Shape);
pub fn globals(
    rows: &[Field],
    nodes: &[Object],
    locales: Vec<String>,
    revision: &str,
) -> (Bindings, Bindings) {
    let mut labels = HashMap::<(&str, &str), HashSet<&str>>::new();
    for line in locales.iter().flat_map(|text| text.lines()) {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Some((kind, id)) = key.split_once("/Name/") else {
            continue;
        };
        if matches!(kind, "Trigger" | "Variable") {
            labels.entry((kind, id)).or_default().insert(value);
        }
    }
    let mut names = HashMap::new();
    for (i, (kind, id, fixed, _)) in nodes.iter().enumerate() {
        if id.is_empty() {
            continue;
        }
        let values = if let Some(value) = fixed.as_deref().filter(|s| !s.is_empty()) {
            HashSet::from([value])
        } else {
            labels.get(&(kind, id)).cloned().unwrap_or_default()
        };
        for label in values {
            let spelling = label.replace([' ', '(', ')', '-'], "");
            if random(&spelling) {
                names
                    .entry((kind.as_str(), spelling))
                    .and_modify(|slot| {
                        if *slot != Some(i) {
                            *slot = None
                        }
                    })
                    .or_insert(Some(i));
            }
        }
    }
    let mut paths = HashMap::new();
    for (path, ..) in rows {
        *paths.entry(path).or_insert(0usize) += 1;
    }
    let (mut variables, mut triggers) = (Bindings::new(), Bindings::new());
    for (path, kind, axes) in rows {
        if paths[path] != 1 {
            continue;
        }
        if path.contains('.') {
            if !revision.is_empty()
                && kind != "DynamicArray"
                && path.starts_with("gv_")
                && path
                    .split('.')
                    .skip(1)
                    .any(|s| unindexed(s).strip_prefix("lv_").is_some_and(random))
            {
                variables.insert(path.clone(), format!("script:{revision}/{path}"));
            }
            continue;
        }
        let Some((prefix, spelling)) = unindexed(path).split_once('_') else {
            continue;
        };
        let gui = match prefix {
            "gv" => "Variable",
            "gt" => "Trigger",
            _ => continue,
        };
        let Some(&Some(i)) = names.get(&(gui, spelling.to_string())) else {
            continue;
        };
        let (_, id, _, shape) = &nodes[i];
        if gui == "Trigger" && kind == "trigger" && axes.is_empty() {
            triggers.insert(id.clone(), spelling.to_string());
        } else if gui == "Variable" {
            let dims: Vec<_> = axes.iter().map(|(_, n)| n.parse().ok()).collect();
            if compatible(kind, &dims, shape, false) {
                variables.insert(path.clone(), id.clone());
            }
        }
    }
    (variables, triggers)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn data() -> Schema {
        (
            vec![("gv_list".into(), "gs_Order".into(), vec![Some(3)])],
            vec![(
                "gs_Order".into(),
                vec![("lv_abcdefghijklmnop".into(), "int".into(), vec![Some(5)])],
            )],
            vec![],
        )
    }
    fn member() -> Variable {
        (
            "01".into(),
            false,
            None,
            ("control".into(), vec!["4".into()], "".into()),
        )
    }
    #[test]
    fn verify_both_axes_and_honor_fixed_names() {
        let one = vec![vec!["01".into()]];
        let schema = data();
        let (edits, pins) = pin(&schema, None, &one, &[member()]).unwrap();
        assert_eq!(edits, [(0, "abcdefghijklmnop".into())]);
        assert_eq!(pins["gv_list[i0].lv_abcdefghijklmnop[i1]"], "01");
        let mut other = data();
        other.0[0].2[0] = Some(4);
        assert_eq!(
            pin(&schema, Some(&other), &one, &[member()]).unwrap(),
            Pins::default()
        );
        let mut named = member();
        named.2 = Some("Chosen".into());
        assert_eq!(pin(&schema, None, &one, &[named]).unwrap(), Pins::default());
    }
    #[test]
    fn duplicate_or_missing_declarations_cannot_decide_identity() {
        let one = vec![vec!["01".into()]];
        let schema = data();
        assert_eq!(
            pin(&schema, None, &one, &[member(), member()]).unwrap(),
            Pins::default()
        );
        let refs = vec![vec!["01".into(), "02".into()]];
        assert_eq!(
            pin(&schema, None, &refs, &[member()]).unwrap(),
            Pins::default()
        );
    }
    #[test]
    fn match_localized_alias_only_when_unique() {
        let rows = vec![("gv_abcdefghijklmnop".into(), "int".into(), vec![])];
        let make = |key: &str| {
            (
                "Variable".into(),
                key.into(),
                None,
                ("dialog".into(), vec![], String::new()),
            )
        };
        let labels = "Variable/Name/11=abc-defghijklmnop\nVariable/Name/12=abcdefghijklmnop";
        let names = globals(&rows, &[make("11")], vec![labels.into()], "");
        assert_eq!(names.0[&rows[0].0], "11");
        assert!(
            globals(&rows, &[make("11"), make("12")], vec![labels.into()], "")
                .0
                .is_empty()
        );
    }
}
