//! Recover the original panel allocation order, including absent cells.
//! The row index always belongs to the constructor. Player remapping applies
//! only to the per-seat payload, never to these addresses.
use super::Plan;
use crate::{keys::binding_key, templates::render, transfer::Fields};
use std::collections::{BTreeSet, HashMap};

pub type Fact = (String, i32, String, i32, Vec<String>);
pub type Grid = (Vec<Fact>, Vec<(String, String)>);

struct Cell<'a> {
    path: String,
    index: i32,
    kind: &'a str,
    anchor: i32,
    required: u32,
}
impl<'a> Cell<'a> {
    fn new((name, index, kind, anchor, effects): &'a Fact) -> Self {
        let mut required = 0;
        for action in effects {
            required |= match action.as_str() {
                "libNtve_gf_SetDialogItemText" => 16,
                "libNtve_gf_SetDialogItemStyle" => 256,
                "libNtve_gf_SetDialogItemImageType" => 1024,
                _ => 0,
            };
        }
        Self {
            path: name.replacen("[]", "[i0]", 1).replacen("[]", "[i1]", 1),
            index: *index,
            kind,
            anchor: *anchor,
            required,
        }
    }
    fn address(&self) -> String {
        let key = binding_key(&self.path, "Control");
        let mut text = format!(r#""{key}"+"_"+IntToString(row50)"#);
        if self.index >= 0 {
            text.push_str(&format!(r#"+"_{}""#, self.index));
        }
        text
    }
    fn step(&self, host: &str, root: &str, columns: &[Cell<'_>], declared: bool) -> String {
        let panel = self.kind == "Panel";
        let parent = if panel {
            host.to_owned()
        } else {
            root.replace("[i0]", "[row50]")
        };
        let field = self
            .path
            .replace("[i0]", "[row50]")
            .replace("[i1]", &format!("[{}]", self.index));
        let relative = if self.anchor < 0 {
            "\"\"".into()
        } else {
            columns[self.anchor as usize].address()
        };
        render(
            galaxy!("PanelRowStep50").trim(),
            &[
                ("cell", &self.address()),
                ("owner", if panel { "shell50" } else { "root50" }),
                ("target", &field),
                ("parent", &parent),
                ("kind", &format!("c_triggerControlType{}", self.kind)),
                ("declared", if declared { "true" } else { "false" }),
                ("relative", &relative),
                ("required", &self.required.to_string()),
            ],
        )
    }
}

pub(super) fn program(
    facts: &[Fact],
    host: &str,
    root: &str,
    plan: &Plan,
    fields: &Fields,
) -> Option<(String, Vec<String>)> {
    let cells: Vec<_> = facts.iter().map(Cell::new).collect();
    let first = cells.first()?;
    if first.path != root
        || first.index != -1
        || first.kind != "Panel"
        || first.anchor != -1
        || first.required != 0
    {
        return None;
    }
    let bounds: HashMap<_, _> = fields
        .iter()
        .filter(|(_, t, _)| t == "Control")
        .map(|(p, _, axes)| (p.as_str(), axes))
        .collect();
    let [(_, height)] = bounds.get(root)?.as_slice() else {
        return None;
    };
    if !(1..=256).contains(&height.parse::<usize>().ok()?) {
        return None;
    }
    let mut used: HashMap<&str, BTreeSet<i32>> = HashMap::new();
    for (i, col) in cells.iter().enumerate() {
        let dims = *bounds.get(col.path.as_str())?;
        if dims.len() != if col.index < 0 { 1 } else { 2 }
            || col.index < -1
            || col.anchor < -1
            || dims[0].1 != *height
            || col.anchor >= i as i32
            || !used.entry(&col.path).or_default().insert(col.index)
        {
            return None;
        }
        if col.index >= 0 {
            let width = dims[1].1.parse::<i32>().ok()?;
            if width > 128 || col.index >= width {
                return None;
            }
        }
        let slot = plan.slots.get(&col.path)?;
        if i > 0 {
            let (owner, kind, _) = slot.panel.as_ref()?;
            if owner != root || kind != &format!("c_triggerControlType{}", col.kind) {
                return None;
            }
        }
    }
    let mut children: Vec<_> = plan
        .slots
        .iter()
        .filter_map(|(name, slot)| {
            let (parent, _, _) = slot.panel.as_ref()?;
            (parent == root).then(|| name.clone())
        })
        .collect();
    if children.is_empty() {
        return None;
    }
    if children.len() > 1 {
        if children.iter().any(|name| !plan.order.contains_key(name)) {
            return None;
        }
        children.sort_by_key(|name| plan.order[name]);
    }
    let mut steps: Vec<_> = cells
        .iter()
        .map(|col| col.step(host, root, &cells, true))
        .collect();
    let mut next = 1;
    for field in &children {
        let indices = used.get(field.as_str())?;
        let kind = cells.get(next)?.kind;
        for &index in indices {
            let cell = cells.get(next)?;
            if cell.path != *field || cell.index != index {
                return None;
            }
            next += 1;
        }
        let dims = bounds[field.as_str()];
        if dims.len() == 2 {
            for index in 0..dims[1].1.parse::<i32>().ok()? {
                if !indices.contains(&index) {
                    let hole = Cell {
                        path: field.clone(),
                        index,
                        kind,
                        anchor: -1,
                        required: 0,
                    };
                    steps.push(hole.step(host, root, &cells, false));
                }
            }
        }
    }
    if next != cells.len() {
        return None;
    }
    let code = render(
        &galaxy!("PanelRows50").replace("// @cells", "@cells"),
        &[
            ("key", &binding_key(host, "Dialog")),
            ("size", height),
            ("root", &first.address()),
            ("cells", &steps.join("\n        ")),
        ],
    );
    Some((code, children))
}
