//! A yielded builder may expose only the prefix constructed so far. Admit
//! the whole family only after the actual worker spill edges agree with the
//! original creation order, including the optional final profile label.
use crate::transfer::{Names, Routes};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edge {
    Parent(String),
    Child(String),
    Profile(String),
    Other,
}

#[derive(Default)]
pub struct Workers(HashMap<String, Option<Vec<Edge>>>);
impl Workers {
    pub fn record(&mut self, trigger: String, edges: Vec<Edge>) {
        if !edges.is_empty() {
            self.0
                .entry(trigger)
                .and_modify(|row| *row = None)
                .or_insert(Some(edges));
        }
    }
}

pub struct Control {
    pub child: String,
    pub callback: String,
    pub trigger: String,
    pub kind: String,
    pub writes: usize,
}
pub struct Staged {
    pub control: Control,
    pub fade: bool,
    pub members: Vec<String>,
    pub profile: Vec<String>,
}

pub struct Ownership {
    pub initializers: Routes,
    pub children: Routes,
    pub private: Names,
    pub imports: Names,
}

pub type Claim = (String, (String, usize));
#[derive(Default)]
pub struct ResultSet {
    pub controls: Vec<Claim>,
    pub panels: Vec<(String, Vec<String>)>,
    pub notes: Vec<String>,
}

impl Ownership {
    fn owner(&self, claim: &Control) -> Option<&str> {
        let parent = self.children.get(&claim.child)?;
        (self.initializers.get(&claim.trigger) == Some(&claim.callback)
            && self.private.contains(parent)
            && !self.imports.contains(&claim.child)
            && !self.imports.contains(parent))
        .then_some(parent)
    }

    pub fn direct(&self, controls: Vec<Control>) -> Vec<Claim> {
        controls
            .into_iter()
            .filter(|c| self.owner(c).is_some())
            .map(|c| (c.child, (c.kind, c.writes)))
            .collect()
    }

    pub fn staged(&self, rows: &[Staged], workers: &Workers) -> ResultSet {
        let mut output = ResultSet::default();
        let index: HashMap<_, _> = rows.iter().map(|row| (&row.control.child, row)).collect();
        let mut ordered = Vec::new();
        let mut owners = HashMap::new();
        for row in rows {
            let claim = &row.control;
            if row.members.first() != Some(&claim.child) {
                continue;
            }
            let Some(parent) = self.owner(claim) else {
                continue;
            };
            let Some(Some(actual)) = workers.0.get(&claim.trigger) else {
                continue;
            };
            if !row.profile.is_empty()
                && row.profile.as_slice() != &row.members[row.members.len() - 1..]
            {
                continue;
            }
            let expected = std::iter::once(Edge::Parent(parent.into()))
                .chain(row.members.iter().cloned().map(Edge::Child))
                .chain(row.profile.iter().cloned().map(Edge::Profile));
            if !expected.eq(actual.iter().cloned()) {
                continue;
            }
            let mut family = std::collections::HashSet::new();
            for key in &row.members {
                let Some(entry) = index.get(key) else { break };
                let child = &entry.control;
                if child.callback != claim.callback
                    || child.trigger != claim.trigger
                    || entry.members != row.members
                    || entry.profile != row.profile
                    || self.owner(child) != Some(parent)
                    || family.contains(key)
                {
                    break;
                }
                family.insert(key);
            }
            if family.len() == row.members.len() {
                ordered.push((parent, row));
                *owners.entry(parent).or_insert(0usize) += 1;
            }
        }
        // Keep the AST order. Conflicting families cannot both own a parent.
        for (parent, row) in ordered {
            if owners[parent] != 1 {
                continue;
            }
            output.panels.push((parent.into(), row.members.clone()));
            for key in &row.members {
                let item = index[key];
                let kind = format!("staged_{}", item.control.kind);
                output
                    .controls
                    .push((key.clone(), (kind, item.control.writes)));
                if item.fade {
                    let reason =
                        "Interpolated transparency. Saved target and remaining time checked.";
                    output
                        .notes
                        .push(format!("Estimated\tControl.Fade\t{key}\t{reason}"));
                }
            }
        }
        output
    }
}

pub fn destruction_escapes(imports: &Names) -> bool {
    [
        "DialogDestroy",
        "DialogControlDestroy",
        "DialogDestroyAll",
        "DialogControlDestroyAll",
    ]
    .iter()
    .any(|s| imports.contains(*s))
}
pub fn ui_escapes(imports: &Names) -> bool {
    destruction_escapes(imports)
        || [
            "DialogControlGetDialog",
            "EventDialogControl",
            "DialogControlLastCreated",
            "DialogLastCreated",
        ]
        .iter()
        .any(|s| imports.contains(*s))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn images() -> Vec<Staged> {
        ["back", "text"]
            .map(|name| Staged {
                control: Control {
                    child: name.into(),
                    callback: "cb".into(),
                    trigger: "go".into(),
                    kind: if name == "text" { "label" } else { "image" }.into(),
                    writes: 1,
                },
                fade: name == "back",
                profile: vec!["text".into()],
                members: vec!["back".into(), "text".into()],
            })
            .into()
    }
    #[test]
    fn only_a_complete_ordered_worker_can_restore_a_staged_family() {
        let mut ownership = Ownership {
            initializers: Routes::from([("go".into(), "cb".into())]),
            children: Routes::from([("back".into(), "box".into()), ("text".into(), "box".into())]),
            private: Names::from(["box".into()]),
            imports: Names::new(),
        };
        let mut edges = vec![
            Edge::Parent("box".into()),
            Edge::Child("back".into()),
            Edge::Child("text".into()),
            Edge::Profile("text".into()),
        ];
        let mut worker = Workers::default();
        worker.record("go".into(), edges.clone());
        let rows = images();
        let proofs = ownership.staged(&rows, &worker);
        assert_eq!(proofs.controls.len(), 2);
        assert_eq!(proofs.notes.len(), 1);
        assert_eq!(proofs.panels.len(), 1);
        assert!(ownership.staged(&rows[..1], &worker).controls.is_empty());
        edges.swap(1, 2);
        let mut swapped = Workers::default();
        swapped.record("go".into(), edges.clone());
        assert!(ownership.staged(&rows, &swapped).controls.is_empty());
        ownership.imports.insert("text".into());
        assert!(ownership.staged(&rows, &worker).controls.is_empty());
        ownership.imports.clear();
        worker.record("go".into(), edges);
        assert!(ownership.staged(&rows, &worker).controls.is_empty());
    }
}
