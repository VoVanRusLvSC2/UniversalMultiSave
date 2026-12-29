//! Attach fallback guards to private XML calls and Galaxy statements together.
//! The caller owns the editor nodes, including any branch annotations.
use super::actions::{Call, Calls};
use std::collections::HashSet;
use ums_galaxy::frames::{gui, registrations::patch};

pub type Edits = (String, Vec<(usize, String)>);

pub struct Guards {
    calls: Calls,
    shared: HashSet<String>,
}

impl Guards {
    pub fn new(rows: Vec<Call>, uses: Vec<String>) -> Self {
        let mut seen = HashSet::new();
        let shared = uses
            .into_iter()
            .filter(|id| !seen.insert(id.clone()))
            .collect();
        Self {
            calls: Calls::new(rows),
            shared,
        }
    }

    /// The script uses character positions, XML uses original call indices.
    /// A mismatch must leave both untouched, even when a prefix lines up.
    pub fn apply(&self, roots: &[String], body: &str) -> Result<Edits, String> {
        let indices = self.calls.waits(roots, &self.shared)?;
        if indices.is_empty() {
            return Ok((body.into(), vec![]));
        }
        let edits = gui::guarded(body, indices.len())?;
        if indices.len() != edits.len() {
            return Ok((body.into(), vec![]));
        }
        let result = patch(body, edits.clone())?;
        Ok((
            result,
            indices
                .into_iter()
                .zip(edits.into_iter().map(|(_, _, s)| s))
                .collect(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_representations_change_together_and_follow_tree_order() {
        let rows = vec![
            ("a".into(), false, vec!["00000242".into()], vec![]),
            ("b".into(), false, vec!["00000242".into()], vec![]),
            ("group".into(), false, vec![], vec!["b".into(), "a".into()]),
        ];
        let private = Guards::new(rows.clone(), vec!["group".into(), "b".into(), "a".into()]);
        let shared = Guards::new(rows, vec!["group".into(), "group".into()]);
        let body = "// действие 🚀\nWait(F(1,2),c_timeGame); /* text */ Wait(0,c_timeReal);";
        let roots = ["group".to_string()];
        let (script, edits) = private.apply(&roots, body).unwrap();
        assert_eq!((edits[0].0, edits[1].0), (1, 0));
        assert_eq!(
            script,
            format!("// действие 🚀\n{} /* text */ {}", edits[0].1, edits[1].1)
        );
        assert!(edits[0].1.contains("F(1,2)"));
        assert_eq!(shared.apply(&roots, body).unwrap(), (body.into(), vec![]));
        let short = "Wait(0,c_timeGame);";
        assert_eq!(
            private.apply(&roots, short).unwrap(),
            (short.into(), vec![])
        );
    }
}
