//! Trigger aliases carry membership only. The owners keep subscriptions,
//! enabled state and counters. Never use a diagnostic as an ownership proof.
use super::{binding_key, Names};
use crate::templates::render;
use std::collections::HashMap;

pub struct Candidate {
    pub row: usize,
    pub diagnostic: usize,
    pub path: String,
    pub sizes: Vec<u32>,
}

pub struct Table {
    pub root: String,
    pub sizes: Vec<u32>,
    pub targets: Vec<String>,
}

/// Array aliases may precede their owners. Both frontends must collect
/// every scalar owner before resolving any table, including forward references.
#[derive(Default)]
pub struct Inventory {
    owners: Names,
    candidates: Vec<Candidate>,
}

impl Inventory {
    pub fn include(
        &mut self,
        row: usize,
        path: &str,
        extents: &[String],
        diagnostic: Option<usize>,
    ) -> Result<(), String> {
        if extents.is_empty() {
            self.owners.insert(path.to_owned());
        }
        if let Some(diagnostic) = diagnostic {
            let sizes = extents
                .iter()
                .map(|size| {
                    size.parse::<u32>()
                        .map_err(|_| format!("Invalid trigger size {size} for {path}"))
                })
                .collect::<Result<_, _>>()?;
            self.candidates.push(Candidate {
                row,
                diagnostic,
                path: path.to_owned(),
                sizes,
            });
        }
        Ok(())
    }
    pub fn resolve(
        self,
        declarations: &HashMap<String, Vec<String>>,
        fixed: &Names,
    ) -> Result<Vec<(Candidate, Table, String)>, String> {
        select(self.candidates, declarations, &self.owners, fixed)
    }
}

fn slots(sizes: &[u32]) -> Result<u32, String> {
    sizes.iter().try_fold(1u32, |total, &size| {
        total
            .checked_mul(size)
            .filter(|&n| n > 0 && n <= i32::MAX as u32)
            .ok_or_else(|| format!("invalid trigger dimensions {sizes:?}"))
    })
}

pub fn select(
    candidates: Vec<Candidate>,
    declarations: &HashMap<String, Vec<String>>,
    owners: &Names,
    fixed: &Names,
) -> Result<Vec<(Candidate, Table, String)>, String> {
    let mut chosen = vec![];
    for candidate in candidates {
        let path = &candidate.path;
        let (base, suffix) = split_member(path);
        let name = base.split('[').next().unwrap();
        let root = format!("{name}{suffix}");
        let Some(targets) = declarations.get(&root) else {
            continue;
        };
        // Array dimensions are applied to the root, never moved from a
        // nested member. Unknown suffixes must retain the ordinary transfer.
        if suffix.contains('[') || base.matches('[').count() != candidate.sizes.len() {
            continue;
        }
        let permanent = candidate.sizes.is_empty() || !suffix.is_empty();
        if targets
            .iter()
            .any(|t| t == path || !owners.contains(t) || permanent && !fixed.contains(t))
        {
            continue;
        }
        let count = slots(&candidate.sizes)?;
        let detail = format!(
            "DispatchArray\ttrigger\t{path}\t{count} slots, {} AST targets, explicit nulls",
            targets.len()
        );
        let table = Table {
            root,
            sizes: candidate.sizes.clone(),
            targets: targets.clone(),
        };
        chosen.push((candidate, table, detail));
    }
    // A selected scalar alias is no longer an independently registered owner.
    // Avoid a forward reference to another table whose slots can be empty.
    let aliases: Names = chosen
        .iter()
        .filter(|(_, t, _)| t.sizes.is_empty())
        .map(|(_, t, _)| t.root.clone())
        .collect();
    chosen.retain(|(_, table, _)| !table.targets.iter().any(|t| aliases.contains(t)));
    Ok(chosen)
}

fn split_member(path: &str) -> (&str, &str) {
    path.split_at(path.find('.').unwrap_or(path.len()))
}

pub fn call(root: &str, phase: u8) -> String {
    let key = binding_key(root, "dispatch");
    let channel = if phase == 2 {
        "UMS.VerifyError"
    } else {
        "UMS.Block"
    };
    let stop = if phase == 1 {
        "return false;"
    } else {
        "return;"
    };
    super::fill(
        super::phases::PARTS["table"],
        &[
            ("key", &key),
            ("step", &phase.to_string()),
            ("issue", channel),
            ("root", root),
            ("stop", stop),
        ],
    )
}

impl Table {
    pub fn emit(&self) -> Result<String, String> {
        let key = binding_key(&self.root, "dispatch");
        let count = slots(&self.sizes)?;
        let mut prefix = String::from("ux");
        while self.root.starts_with(&prefix) || self.targets.iter().any(|t| t.starts_with(&prefix))
        {
            prefix.push('x');
        }
        let (base, suffix) = split_member(&self.root);
        let mut value = base.to_owned();
        let mut stride = count;
        for size in &self.sizes {
            stride /= size;
            value.push_str(&format!("[({prefix}Pos/{stride})%{size}]"));
        }
        value.push_str(suffix);
        let mut encode = vec![];
        let mut decode = vec![];
        for (i, target) in self.targets.iter().enumerate() {
            let id = i + 1;
            encode.push(format!(
                "    if ({prefix}Value=={target}) {{ return {id}; }}"
            ));
            decode.push(format!("    if ({prefix}Id=={id}) {{ return {target}; }}"));
        }
        Ok(render(
            &galaxy!("Dispatch").replace("ux", &prefix),
            &[
                ("fn", &format!("UMSD_{key}")),
                ("key", &key),
                ("count", &count.to_string()),
                ("last", &(count - 1).to_string()),
                ("value", &value),
                ("encode", &encode.join("\n")),
                ("decode", &decode.join("\n")),
            ],
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_phase_reports_the_right_failure_channel() {
        for phase in 0..=2 {
            let code = call("gv_tasks", phase);
            assert!(code.contains(&format!("({phase}))")));
            assert!(code.contains("Invalid trigger table gv_tasks"));
            assert_eq!(code.contains("return false;"), phase == 1);
            assert_eq!(code.contains("UMS.VerifyError"), phase == 2);
            assert_eq!(code.contains("UMS.Block"), phase != 2);
        }
    }
    #[test]
    fn row_major_order_and_no_identifier_capture() {
        let mut t = Table {
            root: "uxTasks.onEnd".into(),
            sizes: vec![5, 7, 3],
            targets: vec!["uxxGoal".into()],
        };
        let code = t.emit().unwrap();
        assert!(code
            .contains("uxTasks[(uxxxPos/21)%5][(uxxxPos/3)%7][(uxxxPos/1)%3].onEnd=uxxxTarget;"));
        assert!(code.contains("uxxxValue==uxxGoal"));
        assert!(code.contains("uxxxPos==104"));
        t.sizes = vec![0];
        assert!(t.emit().is_err());
        t.sizes = vec![65536, 65536];
        assert!(t.emit().is_err());
    }
    #[test]
    fn an_alias_cannot_double_as_an_owner() {
        let declarations = HashMap::from([
            ("a".into(), vec!["f".into()]),
            ("b".into(), vec!["a".into()]),
            ("c".into(), vec!["unknown".into()]),
        ]);
        let make = |row, path: &str, sizes| Candidate {
            row,
            diagnostic: row + 2,
            path: path.into(),
            sizes,
        };
        let chosen = select(
            vec![
                make(1, "a", vec![]),
                make(2, "b[i0]", vec![2]),
                make(3, "c[i0]", vec![4]),
            ],
            &declarations,
            &Names::from(["f".into(), "a".into()]),
            &Names::from(["f".into()]),
        )
        .unwrap();
        assert_eq!(chosen.len(), 1);
        assert_eq!(chosen[0].1.root, "a");
        assert_eq!(chosen[0].0.diagnostic, 3);
    }
}
