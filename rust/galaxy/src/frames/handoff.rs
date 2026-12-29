//! Direct zero-tick waits divide the native creation call from the implicit
//! LastCreated getter. Capture its operands, never the transient engine ID.
use super::continuation::{edit::statement, Program};
use crate::{
    liveness::locals::Pair,
    templates::{fill, sections},
};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::LazyLock,
};
pub mod stage;
static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("FrameHandoff")));

#[derive(Default)]
pub struct Scope {
    pub invalid: bool,
    pub functions: HashSet<String>,
    pub calls: HashSet<String>,
    pub globals: HashMap<String, Option<Vec<String>>>,
    pub constants: HashSet<String>,
}
impl Scope {
    pub fn factories(&self) -> bool {
        !self.invalid
            && ![
                "DialogCreate",
                "DialogControlCreate",
                "DialogLastCreated",
                "DialogControlLastCreated",
                "Wait",
                "StringExternal",
                "StringToText",
                "DialogControlSetPosition",
                "PlayerGroupAll",
                "IntToText",
                "Color",
                "ColorWithAlpha",
                "libNtve_gf_CreateDialogItemButton",
                "libNtve_gf_CreateDialogItemLabel",
            ]
            .iter()
            .any(|name| self.functions.contains(*name))
            && ![
                "DialogDestroy",
                "DialogControlDestroy",
                "DialogDestroyAll",
                "DialogControlDestroyAll",
            ]
            .iter()
            .any(|n| self.calls.contains(*n))
    }
    pub fn profiles(&self) -> bool {
        !self.invalid
            && !["BankLoad", "BankLastCreated", "BankValueGetAsInt"]
                .iter()
                .any(|n| self.functions.contains(*n))
    }
}

pub type Ref = (String, Vec<(bool, String)>);
pub type Creation = (bool, String, Vec<Ref>, String, Vec<String>, String, String);
pub type Bounds = Vec<Pair>;
pub type Handoff = (bool, String, HashSet<String>, Bounds);
pub type Site = (usize, usize, usize);

#[derive(Default)]
pub struct Pending {
    pub items: Vec<(usize, Handoff)>,
    pub targets: Vec<(usize, (String, bool))>,
    pub profiles: Vec<(usize, Pair)>,
    pub label: Option<String>,
}

fn literal_in_range(limit: &str, index: &str) -> bool {
    if limit.len() > 10 || index.len() > 10 {
        return false;
    }
    matches!((limit.parse::<u64>(),index.parse::<u64>()),(Ok(n),Ok(i)) if i<n)
}

pub struct Inputs<'a> {
    pub scope: &'a Scope,
    pub declarations: &'a str,
    pub scalars: &'a [Pair],
}

impl Inputs<'_> {
    pub fn integer(&self, name: &str) -> bool {
        self.scalars
            .iter()
            .any(|(kind, n)| kind == "int" && n == name)
    }
    fn capture(&self, refs: &[Ref], constants: &[String]) -> Option<(HashSet<String>, Bounds)> {
        let mut captured = HashSet::new();
        let mut bounds = BTreeSet::new();
        for (name, path) in refs {
            if self.declarations.contains(name) {
                return None;
            }
            let sizes = self.scope.globals.get(name)?.as_ref()?;
            if sizes.len() != path.len() {
                return None;
            }
            for ((literal, value), limit) in path.iter().zip(sizes) {
                if *literal {
                    if !literal_in_range(limit, value) {
                        return None;
                    }
                } else if self.integer(value) {
                    captured.insert(value.clone());
                    bounds.insert((value.clone(), limit.clone()));
                } else {
                    return None;
                }
            }
        }
        for name in constants {
            if self
                .scalars
                .iter()
                .any(|(k, n)| n == name && matches!(k.as_str(), "int" | "fixed"))
            {
                captured.insert(name.clone());
            } else if self.scope.globals.contains_key(name)
                || !self.scope.constants.contains(name)
                || self.declarations.contains(name)
            {
                return None;
            }
        }
        Some((captured, bounds.into_iter().collect()))
    }
}

impl Pending {
    pub fn bind(&mut self, program: &mut Program, input: &Inputs, site: Site, plan: Creation) {
        let (first, pc_row, end) = site;
        let (child, target, refs, ctor, constants, setup, text) = plan;
        let Some((mut captured, bounds)) = input.capture(&refs, &constants) else {
            return;
        };
        if setup.is_empty() != (end == pc_row + 1) {
            return;
        }
        let pc = program.rows[pc_row].0;
        let caption = if text.is_empty() {
            String::new()
        } else {
            captured.insert("uwHandoffText".into());
            fill(PARTS["caption"], &[("text", &text)]) + " "
        };
        let mut original = program.rows[pc_row + 1].1.clone();
        if !setup.is_empty() {
            original.push('\n');
            original.push_str(&std::mem::take(&mut program.rows[end].1));
        }
        program.rows[first].1 = fill(
            PARTS["constructor"],
            &[("caption", &caption), ("ctor", &ctor)],
        );
        program.rows[pc_row + 1].1 = fill(
            PARTS["resume"],
            &[
                ("setup", &setup),
                ("target", &target),
                ("original", &original),
            ],
        );
        self.items.push((pc, (child, ctor, captured, bounds)));
        self.targets.push((pc, (target, child)));
    }
    pub fn setter(&mut self, p: &mut Program, i: usize, label: String, setter: &str) {
        let line = &mut p.rows[i].1;
        *line = fill(PARTS["profile"], &[("setter", setter), ("original", line)]);
        self.label = Some(label)
    }
}

/// A placement setter between the constructor and assignment is part of
/// the proof. Never take the next statement from a neighbouring block.
pub fn tail(p: &Program, indices: &[usize]) -> Option<usize> {
    let &i = indices.first()?;
    let after = &p.rows[i];
    if !statement(after) {
        return None;
    }
    if after.1.contains("DialogControlSetPosition") {
        if let Some(&j) = indices.get(1).filter(|&&j| statement(&p.rows[j])) {
            return Some(j);
        }
    }
    (after.1.contains("LastCreated") || after.1.contains("DialogControlSetPosition")).then_some(i)
}
