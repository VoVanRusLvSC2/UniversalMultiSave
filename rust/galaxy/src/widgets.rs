//! A control can be reused only when its own slot and its owning window
//! both have a single known factory and neither value escapes.
use std::collections::{BTreeMap, HashMap, HashSet};

pub type Factory = (String, String, Option<String>);
#[derive(Default)]
pub struct Lifetimes {
    factories: Vec<Factory>,
    uses: HashMap<String, usize>,
    escaped: HashSet<String>,
    late: BTreeMap<usize, Vec<usize>>,
}
pub type Bindings = Vec<(String, String)>;
pub type Guards = BTreeMap<usize, Vec<usize>>;

impl Lifetimes {
    pub fn add(
        &mut self,
        file: usize,
        factories: Vec<Factory>,
        unsafe_paths: Vec<String>,
        late: Vec<usize>,
    ) {
        for (path, _, _) in &factories {
            *self.uses.entry(path.clone()).or_default() += 1;
        }
        self.factories.extend(factories);
        self.escaped.extend(unsafe_paths);
        if !late.is_empty() {
            self.late.insert(file, late);
        }
    }

    fn safe(&self, path: &str) -> bool {
        !path.contains('?')
            && self.uses.get(path) == Some(&1)
            && !self.escaped.contains(path)
            && !path
                .match_indices(['.', '['])
                .any(|(index, _)| self.escaped.contains(&path[..index]))
    }

    pub fn resolve(self) -> (Bindings, Guards) {
        let guarded = !self.late.is_empty();
        let mut dialogs = HashSet::new();
        let mut rows = Vec::new();
        for (path, kind, _) in &self.factories {
            if kind == "Dialog" && self.safe(path) && !(guarded && path.contains("[]")) {
                dialogs.insert(path.as_str());
                rows.push((
                    path.clone(),
                    if guarded { path.clone() } else { kind.clone() },
                ));
            }
        }
        for (path, kind, parent) in &self.factories {
            let Some(parent) = parent else { continue };
            if kind == "Control" && dialogs.contains(parent.as_str()) && self.safe(path) {
                rows.push((
                    path.clone(),
                    if guarded {
                        parent.clone()
                    } else {
                        kind.clone()
                    },
                ));
            }
        }
        (rows, self.late)
    }
}

/// AST positions count Unicode scalars. Validate every insertion first and
/// emit the script once, including the original arguments exactly once.
pub fn guard(source: &str, mut offsets: Vec<usize>, marker: &str) -> Result<String, String> {
    offsets.sort_unstable();
    offsets.dedup();
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars();
    let mut prev = 0;
    for offset in offsets {
        out.extend(chars.by_ref().take(offset - prev));
        if !chars.as_str().starts_with("DialogDestroy") {
            return Err("Unexpected dialog lifetime AST span".into());
        }
        out.push_str(marker);
        out.push(' ');
        prev = offset;
    }
    out.push_str(chars.as_str());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn family() -> Vec<Factory> {
        vec![
            ("panel".into(), "Dialog".into(), None),
            ("rows[].item".into(), "Control".into(), Some("panel".into())),
        ]
    }
    #[test]
    fn escaped_parent_and_multiple_creation() {
        for unsafe_path in ["rows", "rows[]", "panel", "rows[].item"] {
            let mut proof = Lifetimes::default();
            proof.add(0, family(), vec![], vec![]);
            proof.add(1, vec![], vec![unsafe_path.into()], vec![]);
            assert_eq!(proof.resolve().0.len(), usize::from(unsafe_path != "panel"));
        }
        let mut proof = Lifetimes::default();
        proof.add(0, family(), vec![], vec![]);
        proof.add(1, vec![family()[0].clone()], vec![], vec![]);
        assert!(proof.resolve().0.is_empty());
    }
    #[test]
    fn late_destroy_requires_scalar_parent() {
        let mut proof = Lifetimes::default();
        proof.add(0, family(), vec![], vec![]);
        proof.add(
            1,
            vec![("windows[]".into(), "Dialog".into(), None)],
            vec![],
            vec![2],
        );
        let (bindings, guards) = proof.resolve();
        assert_eq!(bindings.len(), 2);
        assert!(bindings.iter().all(|(_, owner)| owner == "panel"));
        assert_eq!(guards[&1], [2]);
        let input = "🚀 DialogDestroy(F());DialogDestroy(G());";
        assert_eq!(
            guard(input, vec![21, 2, 2], "Mark();").unwrap(),
            "🚀 Mark(); DialogDestroy(F());Mark(); DialogDestroy(G());"
        );
        assert!(guard(input, vec![1], "Mark();").is_err());
    }
}
