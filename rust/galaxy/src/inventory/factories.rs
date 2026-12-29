//! Plan scalar and indexed UI constructors in source order. The AST may
//! describe a whole array even if only selected cells have an independent
//! constructor. Keep the remaining cells on the original transfer route.
use super::policy::Field;
use crate::transfer::{registry::layout::declaration, Names, Routes};
use std::collections::{BTreeSet, HashMap, HashSet};

pub struct Cell {
    pub target: String,
    pub window: Option<String>,
    pub source: String,
}
pub enum Body {
    Single(String),
    Indexed(Vec<Cell>),
}
pub struct Recipe {
    pub name: String,
    pub owner: String,
    pub body: Body,
    pub members: Vec<String>,
}

pub type Constructor = (String, (String, String));
#[derive(Default)]
pub struct Factories {
    pub code: Vec<Constructor>,
    pub notes: Vec<String>,
}

impl Factories {
    pub fn build(
        recipes: &[Recipe],
        observed: &Names,
        borrowed: &Names,
        missing: &Names,
    ) -> Result<Self, String> {
        let registered: Names = observed.iter().map(|name| declaration(name)).collect();
        let by_name: HashMap<_, _> = recipes
            .iter()
            .map(|recipe| (&recipe.name, recipe))
            .collect();
        let mut output = Self::default();
        for recipe in recipes {
            let owner = &recipe.name;
            if !recipe.owner.is_empty()
                || !registered.contains(owner)
                || recipe
                    .members
                    .iter()
                    .any(|key| !registered.contains(key) || missing.contains(key))
            {
                continue;
            }
            let mut members = HashSet::new();
            match &recipe.body {
                Body::Indexed(rows) => {
                    let mut windows = HashSet::new();
                    for entry in rows {
                        windows.insert(&entry.target);
                        output
                            .code
                            .push((entry.target.clone(), (String::new(), entry.source.clone())));
                    }
                    for name in &recipe.members {
                        if !members.insert(name) {
                            continue;
                        }
                        let Some(child) = by_name.get(name).filter(|child| child.owner == *owner)
                        else {
                            return Err(format!("Missing indexed child {name} for {owner}"));
                        };
                        let Body::Indexed(cells) = &child.body else {
                            return Err(format!("Expected indexed child {name}"));
                        };
                        for cell in cells {
                            let target = &cell.target;
                            let window = cell
                                .window
                                .as_ref()
                                .ok_or_else(|| format!("Missing indexed owner for {target}"))?;
                            if !windows.contains(window) {
                                return Err(format!("Unknown indexed owner {window} for {target}"));
                            }
                            output
                                .code
                                .push((target.clone(), (window.clone(), cell.source.clone())));
                        }
                    }
                }
                Body::Single(body) => {
                    output
                        .code
                        .push((owner.clone(), (String::new(), body.clone())));
                    for name in &recipe.members {
                        if borrowed.contains(name) {
                            output.notes.push(format!(
                                "BorrowedReplay49\tControl\t{}\t{owner}",
                                name.replace("[]", "[i0]")
                            ));
                        }
                        // A loop may contribute several uses of a declaration.
                        // It still has one compiled constructor per target.
                        if !members.insert(name) {
                            continue;
                        }
                        let Some(child) = by_name.get(name).filter(|child| child.owner == *owner)
                        else {
                            continue;
                        };
                        match &child.body {
                            Body::Single(source) => output
                                .code
                                .push((name.clone(), (owner.clone(), source.clone()))),
                            Body::Indexed(rows) => {
                                for cell in rows {
                                    output.code.push((
                                        cell.target.clone(),
                                        (owner.clone(), cell.source.clone()),
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut seen = HashSet::new();
        for (name, (parent, _)) in &output.code {
            if !seen.insert(name) {
                return Err(format!("Duplicate UI constructor for {name}"));
            }
            let kind = if parent.is_empty() {
                "Dialog"
            } else {
                "Control"
            };
            let detail = "Generation-checked UI projection from an editable include.";
            output
                .notes
                .push(format!("ScalarWidgetFactory\t{kind}\t{name}\t{detail}"));
        }
        Ok(output)
    }
}

pub struct Row {
    pub parent: String,
    pub low: i64,
    pub high: i64,
    pub layers: Option<Vec<Option<usize>>>,
}

#[derive(Default)]
pub struct Loops {
    pub observed: Names,
    pub conflicts: Names,
    pub direct: Names,
    pub borrowed: Names,
    pub effects: Names,
    pub payloads: Names,
    pub children: HashMap<String, Row>,
    pub members: HashMap<String, Names>,
}
fn root(path: &str) -> &str {
    path.split(['.', '[']).next().unwrap()
}

impl Row {
    fn fits(&self, field: &Field) -> bool {
        let Some((_, size)) = field.axes.first() else {
            return false;
        };
        if self.low < 0
            || self.low >= self.high
            || size.parse::<i64>().map_or(true, |n| self.high > n)
        {
            return false;
        }
        match self.layers.as_deref() {
            None => field.axes.len() == 1 && field.path.ends_with("[i0]"),
            Some([None]) => field.axes.len() == 1,
            Some(columns) => {
                field.axes.len() == 2
                    && !columns.is_empty()
                    && field.axes[1].1.parse::<usize>().is_ok_and(|width| {
                        columns.iter().all(|index| index.is_some_and(|i| i < width))
                    })
            }
        }
    }
}

impl Loops {
    pub fn repairs(&self, fields: &[Field], roots: &Names) -> Vec<(String, String)> {
        let ready: HashSet<_> = fields
            .iter()
            .filter(|row| row.kind == "Dialog" && roots.contains(&row.path))
            .map(|row| &row.path)
            .collect();
        let mut available = vec![];
        for field in fields {
            let path = &field.path;
            if field.kind != "Control" || !self.observed.contains(path) {
                continue;
            }
            let key = declaration(path);
            let Some(row) = self.children.get(&key) else {
                continue;
            };
            if !(self.direct.contains(&key)
                || self.borrowed.contains(&key) && self.effects.contains(&key))
            {
                continue;
            }
            if row.fits(field)
                && ready.contains(&row.parent)
                && !row.parent.contains('[')
                && self
                    .members
                    .get(&row.parent)
                    .is_some_and(|group| group.contains(&key))
                && !self.conflicts.contains(root(path))
                && !self.conflicts.contains(root(&row.parent))
            {
                available.push((path.clone(), key));
            }
        }
        available
    }

    pub fn missing(&self, available: &[(String, String)]) -> Names {
        let present: HashSet<_> = available.iter().map(|(path, _)| path).collect();
        let keys: HashSet<_> = available.iter().map(|(_, key)| key).collect();
        let mut missing: Names = self
            .payloads
            .iter()
            .filter(|p| !present.contains(p))
            .map(|p| declaration(p))
            .collect();
        for (name, row) in &self.children {
            if row.layers.is_some() && !keys.contains(name) {
                missing.insert(name.clone());
            }
        }
        missing
    }
}

#[derive(Default)]
pub struct Expansion {
    pub cells: Vec<(usize, Option<String>)>,
    pub fallback: Routes,
}

pub fn expand(fields: &[Field], observed: &Names, compiled: &Names) -> Result<Expansion, String> {
    let mut groups = HashMap::<_, BTreeSet<usize>>::new();
    for target in compiled.iter().filter(|name| name.contains('[')) {
        let slot = target
            .rsplit_once('[')
            .and_then(|(_, tail)| tail.strip_suffix(']'))
            .and_then(|raw| raw.parse::<usize>().ok().filter(|v| v.to_string() == raw))
            .ok_or_else(|| format!("Invalid indexed UI target {target}"))?;
        if !groups.entry(declaration(target)).or_default().insert(slot) {
            return Err(format!("Duplicate indexed UI target {target}"));
        }
    }
    let mut out = Expansion::default();
    for (i, field) in fields.iter().enumerate() {
        let path = &field.path;
        let Some(slots) = groups
            .get(&declaration(path))
            .filter(|_| observed.contains(path))
        else {
            out.cells.push((i, None));
            continue;
        };
        let width = field
            .axes
            .first()
            .and_then(|(_, n)| n.parse::<usize>().ok())
            .unwrap_or_default();
        if !matches!(field.kind.as_str(), "Control" | "Dialog")
            || field.axes.len() != 1
            || !path.ends_with("[i0]")
            || slots.last().is_some_and(|&n| n >= width)
        {
            return Err(format!("Unresolved indexed UI binding {path}"));
        }
        for slot in slots {
            out.cells
                .push((i, Some(format!("{}[{slot}]", &path[..path.len() - 4]))));
        }
        if slots.len() < width {
            out.cells.push((i, None));
            out.fallback.insert(
                path.clone(),
                slots
                    .iter()
                    .map(|n| format!("i0!={n}"))
                    .collect::<Vec<_>>()
                    .join(" && "),
            );
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(path: &str, kind: &str, widths: &[usize]) -> Field {
        Field {
            path: path.into(),
            kind: kind.into(),
            axes: widths
                .iter()
                .enumerate()
                .map(|(i, n)| (format!("i{i}"), n.to_string()))
                .collect(),
        }
    }
    #[test]
    fn specialization_keeps_holes_without_repeating_known_cells() {
        let fields = [row("items[i0]", "Control", &[5])];
        let observed = Names::from(["items[i0]".into()]);
        let mut compiled = Names::from(["items[3]".into(), "items[0]".into()]);
        let out = expand(&fields, &observed, &compiled).unwrap();
        assert_eq!(out.fallback["items[i0]"], "i0!=0 && i0!=3");
        assert_eq!(
            out.cells,
            [
                (0, Some("items[0]".into())),
                (0, Some("items[3]".into())),
                (0, None)
            ]
        );
        for invalid in ["items[5]", "items[00]", "items[-1]", "items[next()]"] {
            compiled.insert(invalid.into());
            assert!(expand(&fields, &observed, &compiled).is_err());
            compiled.remove(invalid);
        }
    }
    #[test]
    fn one_missing_layer_blocks_the_parent_factory() {
        let path = "art[i0][i1]";
        let observed = Names::from([path.into(), "box".into()]);
        let mut loops = Loops {
            observed,
            direct: Names::from(["art[][]".into()]),
            children: HashMap::from([(
                "art[][]".into(),
                Row {
                    parent: "box".into(),
                    low: 0,
                    high: 4,
                    layers: Some(vec![Some(1), Some(0)]),
                },
            )]),
            members: HashMap::from([("box".into(), Names::from(["art[][]".into()]))]),
            ..Default::default()
        };
        let recipes = [Recipe {
            name: "box".into(),
            owner: String::new(),
            body: Body::Single("Build();".into()),
            members: vec!["art[][]".into()],
        }];
        let test = |loops: &Loops, width| {
            let fields = [row("box", "Dialog", &[]), row(path, "Control", &[4, width])];
            let repair = loops.repairs(&fields, &Names::from(["box".into()]));
            Factories::build(
                &recipes,
                &loops.observed,
                &Names::new(),
                &loops.missing(&repair),
            )
            .unwrap()
            .code
            .len()
        };
        assert_eq!(test(&loops, 2), 1);
        assert_eq!(test(&loops, 1), 0);
        loops.conflicts.insert("art".into());
        assert_eq!(test(&loops, 2), 0);
    }
    #[test]
    fn indexed_child_cannot_attach_to_a_missing_window() {
        let mut recipes = [
            Recipe {
                name: "boxes[]".into(),
                owner: String::new(),
                body: Body::Indexed(vec![Cell {
                    target: "boxes[1]".into(),
                    window: None,
                    source: "Create();".into(),
                }]),
                members: vec!["icons[]".into()],
            },
            Recipe {
                name: "icons[]".into(),
                owner: "boxes[]".into(),
                body: Body::Indexed(vec![Cell {
                    target: "icons[3]".into(),
                    window: Some("boxes[2]".into()),
                    source: "Icon();".into(),
                }]),
                members: vec![],
            },
        ];
        let observed = Names::from(["boxes[i0]".into(), "icons[i0]".into()]);
        let build =
            |rows: &[Recipe]| Factories::build(rows, &observed, &Names::new(), &Names::new());
        assert!(build(&recipes).is_err());
        let Body::Indexed(rows) = &mut recipes[1].body else {
            unreachable!()
        };
        rows[0].window = Some("boxes[1]".into());
        let code = build(&recipes).unwrap().code;
        assert_eq!(code[0].0, "boxes[1]");
        assert_eq!(code[1].1 .0, code[0].0);
    }
}
