//! A layer group is one allocation unit. Prove all its members before
//! publishing any of them, including when a single field spans several layers.
use super::{
    dimensions::{Counts, Dimensions},
    fragment::Fragment,
};
use crate::{
    keys::binding_key,
    templates::render,
    transfer::{profiles, projection::Effects, registry::Registry, Names, Routes},
};
use std::collections::{BTreeMap, HashMap};

pub struct Scope<'a> {
    pub registry: &'a Registry,
    pub dims: Dimensions,
    pub observed: Routes,
    pub counts: Counts,
    pub windows: Names,
    pub controls: HashMap<String, (String, Effects)>,
    pub pointers: Names,
    pub occupied: Names,
    pub parents_with_members: Names,
}
pub enum Argument {
    Expression(String),
    Texture(Vec<String>),
}
pub struct Layer {
    pub name: String,
    pub column: Option<usize>,
    pub kind: String,
    pub args: Vec<Argument>,
}
pub struct Family {
    pub owner: String,
    pub prefix: String,
    pub low: usize,
    pub high: usize,
    pub rows: Vec<Layer>,
}
#[derive(Default, Debug, Clone)]
pub struct Slots {
    pub columns: Vec<Option<usize>>,
    pub order: Vec<usize>,
}
impl Slots {
    fn fits(&self, dims: &[usize], high: usize) -> bool {
        match dims {
            [height] => high <= *height && self.columns == [None],
            [height, width] => {
                high <= *height
                    && self
                        .columns
                        .iter()
                        .all(|c| c.is_some_and(|col| col < *width))
            }
            _ => false,
        }
    }
    pub fn describe(&self) -> String {
        self.order
            .iter()
            .zip(&self.columns)
            .map(|(i, c)| format!("{i}:{}", c.map_or_else(|| "-".into(), |n| n.to_string())))
            .collect::<Vec<_>>()
            .join(",")
    }
}
pub struct Candidate {
    pub source: String,
    pub fragment: Fragment,
    pub fields: Vec<(String, Slots)>,
}
impl Scope<'_> {
    fn eligible(&self, path: &str, kind: &str, slots: &Slots, high: usize) -> bool {
        let Some((native, effects)) = self.controls.get(path) else {
            return false;
        };
        if self.occupied.contains(path)
            || self.observed.get(path).map(String::as_str) != Some("Control")
            || self.counts.get(path) != Some(&slots.columns.len())
            || !self
                .dims
                .get(path)
                .is_some_and(|dims| slots.fits(dims, high))
            || native.strip_prefix("c_triggerControlType") != Some(kind)
            || !effects.escapes.is_empty()
            || !effects.events.is_empty() && !self.pointers.contains(path)
        {
            return false;
        }
        let allowed = profiles::covered(kind, &effects.makers, &effects.baseline);
        effects
            .writes
            .iter()
            .all(|key| key != "DialogControlDestroy" && allowed.contains(key))
    }

    pub fn compile(&self, family: &Family) -> Option<Candidate> {
        let Family {
            owner,
            prefix,
            low,
            high,
            rows,
        } = family;
        if self.parents_with_members.contains(owner)
            || !self.windows.contains(owner)
            || !self.dims.get(owner).is_some_and(Vec::is_empty)
            || self.counts.get(owner) != Some(&1)
            || self.observed.get(owner)?.as_str() != "Dialog"
            || owner.split('.').next() == Some("i0")
            || rows.is_empty()
            || low >= high
            || *high > 512
        {
            return None;
        }
        let mut members = Vec::<(String, Slots)>::new();
        let mut indices = HashMap::<String, usize>::new();
        let mut kinds = HashMap::new();
        let mut required = vec![owner.clone()];
        let mut calls = Vec::new();
        let mut locals = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            if row.name.split('.').next() == Some("i0") {
                return None;
            }
            let key = format!(
                "{}{}",
                row.name,
                if row.column.is_some() { "[][]" } else { "[]" }
            );
            let index = *indices.entry(key.clone()).or_insert_with(|| {
                members.push((key.clone(), Slots::default()));
                members.len() - 1
            });
            let slots = &mut members[index].1;
            if slots.columns.contains(&row.column)
                || kinds
                    .insert(key.clone(), &row.kind)
                    .is_some_and(|kind| kind != &row.kind)
            {
                return None;
            }
            slots.columns.push(row.column);
            slots.order.push(i);
            required.push(key);
            let mut args = vec![owner.clone()];
            for arg in &row.args {
                match arg {
                    Argument::Expression(s) => args.push(s.clone()),
                    Argument::Texture(values) => {
                        if values.len() != high - low {
                            return None;
                        }
                        let var = format!("umsLayerTexture{i}");
                        if args.contains(&var) {
                            return None;
                        }
                        locals.push(format!("string {var};"));
                        for (offset, texture) in values.iter().enumerate() {
                            calls.push(format!("if (i0=={}) {{ {var}={texture}; }}", low + offset));
                        }
                        args.push(var);
                    }
                }
            }
            let col = row.column.map(|n| format!("[{n}]")).unwrap_or_default();
            calls.push(format!(
                "libNtve_gf_CreateDialogItem{}({}); {}[i0]{col}=DialogControlLastCreated();",
                row.kind,
                args.join(", "),
                row.name
            ));
        }
        let counts = members
            .iter()
            .map(|(key, slots)| (key.clone(), slots.order.len()))
            .collect();
        if !self.registry.private(
            owner,
            members.iter().map(|p| p.0.clone()).collect(),
            &Default::default(),
            &counts,
        ) || members
            .iter()
            .any(|(path, slots)| !self.eligible(path, kinds[path], slots, *high))
        {
            return None;
        }
        let source = render(
            galaxy!("LayerConstructor"),
            &[
                ("locals", &locals.join(" ")),
                ("prefix", prefix),
                ("low", &low.to_string()),
                ("high", &high.to_string()),
                ("body", &calls.join("\n        ")),
            ],
        );
        Some(Candidate {
            source,
            fields: members,
            fragment: Fragment {
                required,
                indexed: Names::new(),
                borrowed: Names::new(),
                bounded: true,
                layered: true,
            },
        })
    }
}
#[derive(Clone)]
pub struct Child {
    pub path: String,
    pub parent: String,
    pub low: usize,
    pub high: usize,
    pub slots: Option<Slots>,
}

pub fn guards(children: Vec<Child>) -> Result<(Vec<String>, Vec<String>), String> {
    let mut groups = Vec::<((String, usize, usize), BTreeMap<usize, String>)>::new();
    let mut positions = HashMap::new();
    let mut notes = Vec::new();
    for Child {
        path,
        parent,
        low,
        high,
        slots,
    } in children
    {
        let details = format!("Control\t{path}\t{parent}\t{low}\t{high}");
        let Some(slots) = slots else {
            notes.push((path, format!("LoopRepair50\t{details}")));
            continue;
        };
        if slots.columns.len() != slots.order.len() || slots.order.is_empty() {
            return Err(format!("Incomplete layer order for {path}"));
        }
        notes.push((
            path.clone(),
            format!("LayerRow50\t{details}\t{}", slots.describe()),
        ));
        let key = (parent.clone(), low, high);
        let index = *positions.entry(key.clone()).or_insert_with(|| {
            groups.push((key, BTreeMap::new()));
            groups.len() - 1
        });
        let binding = binding_key(&path, "Control");
        for (pos, column) in slots.order.into_iter().zip(slots.columns) {
            let mut slot = format!(r#""{binding}"+"_"+IntToString(i0)"#);
            let mut target = path.clone();
            if let Some(col) = column {
                slot.push_str(&format!(r#"+"_"+IntToString({col})"#));
                target = path.replace("[i1]", &format!("[{col}]"));
            }
            let check=format!("if (!UMSL47_Owns({slot},true,{target}) || !UMSL47_ChildLive({target},{parent})) {{ return false; }}");
            if groups[index].1.insert(pos, check).is_some() {
                return Err(format!("Duplicate layer {pos} for {parent}"));
            }
        }
    }
    let mut code = Vec::new();
    for ((owner, low, high), checks) in groups {
        if checks.keys().copied().ne(0..checks.len()) {
            return Err(format!("Missing layer for {owner}"));
        }
        code.push(render(
            galaxy!("LayerRow50"),
            &[
                ("id", &binding_key(&owner, "Dialog")),
                ("low", &low.to_string()),
                ("high", &high.to_string()),
                (
                    "checks",
                    &checks.into_values().collect::<Vec<_>>().join("\n        "),
                ),
            ],
        ));
    }
    notes.sort();
    Ok((notes.into_iter().map(|p| p.1).collect(), code))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn child(path: &str, seq: usize) -> Child {
        Child {
            path: path.into(),
            parent: "parent".into(),
            low: 1,
            high: 5,
            slots: Some(Slots {
                columns: vec![None],
                order: vec![seq],
            }),
        }
    }
    #[test]
    fn checks_keep_paint_order_and_diagnostics_are_sorted() {
        let (notes, code) = guards(vec![child("top[i0]", 1), child("base[i0]", 0)]).unwrap();
        assert_eq!(code.len(), 1);
        assert!(code[0].find("base[i0]").unwrap() < code[0].find("top[i0]").unwrap());
        assert!(notes[0].contains("base[i0]"));
    }
    #[test]
    fn broken_groups_are_not_publishable() {
        assert!(guards(vec![child("a", 0), child("b", 0)]).is_err());
        assert!(guards(vec![child("a", 1)]).is_err());
        let slots = Slots {
            columns: vec![Some(3), Some(1)],
            order: vec![0, 2],
        };
        assert!(slots.fits(&[5, 4], 5));
        assert!(!slots.fits(&[5, 3], 5));
        assert!(!slots.fits(&[4, 4], 5));
    }
}
