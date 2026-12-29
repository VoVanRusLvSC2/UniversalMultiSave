//! TriggerData identities are local to one XML library. An unqualified ID
//! is meaningful only alongside its element type and owning library.
use super::Item;
use std::collections::{HashMap, HashSet};

pub type Edge = (String, String, String);
pub type Definition = (Item, Vec<Edge>);
pub type Call = (String, bool, Vec<String>, Vec<String>);

fn ephemeral(key: &Item) -> bool {
    matches!(key.0.as_str(), "FunctionCall" | "Param" | "Comment")
}

/// Return original element indices, never IDs. An ambiguous declaration or
/// incomplete ID must survive along with every argument it may depend on.
pub fn detached(library: &str, roots: &[Edge], definitions: &[Definition]) -> Vec<usize> {
    let mut ids = HashMap::<(&str, &str), Vec<usize>>::new();
    for (i, (key, _)) in definitions.iter().enumerate() {
        if ephemeral(key) {
            ids.entry((&key.0, &key.1)).or_default().push(i);
        }
    }
    let mut pending = vec![roots];
    let mut used = vec![false; definitions.len()];
    for (i, (key, refs)) in definitions.iter().enumerate() {
        if !ephemeral(key) || key.1.is_empty() || ids[&(key.0.as_str(), key.1.as_str())].len() != 1
        {
            used[i] = true;
            pending.push(refs);
        }
    }
    while let Some(refs) = pending.pop() {
        for (owner, kind, id) in refs {
            if !owner.is_empty() && owner != library {
                continue;
            }
            if let Some(matches) = ids.get(&(kind.as_str(), id.as_str())) {
                for &i in matches {
                    if !used[i] {
                        used[i] = true;
                        pending.push(&definitions[i].1);
                    }
                }
            }
        }
    }
    used.iter()
        .enumerate()
        .filter_map(|(i, live)| (!live).then_some(i))
        .collect()
}

#[derive(Default)]
pub struct Calls {
    rows: Vec<Call>,
    index: HashMap<String, usize>,
}

impl Calls {
    pub fn new(rows: Vec<Call>) -> Self {
        let mut index = HashMap::new();
        for (i, (id, ..)) in rows.iter().enumerate() {
            if !id.is_empty() {
                index
                    .entry(id.clone())
                    .and_modify(|slot| *slot = usize::MAX)
                    .or_insert(i);
            }
        }
        Self { rows, index }
    }
    fn native(&self, id: &str, key: &str) -> bool {
        self.index
            .get(id)
            .and_then(|i| self.rows.get(*i))
            .is_some_and(|(_, off, defs, _)| !off && defs.len() == 1 && defs[0] == key)
    }
    pub fn delayed(&self, events: &[String], actions: &[String]) -> bool {
        events.len() == 1
            && actions.len() >= 2
            && self.native(&events[0], "00000120")
            && self.native(&actions[0], "00000242")
    }
    pub fn direct(&self, ids: &[String]) -> usize {
        ids.iter().filter(|id| self.native(id, "00000242")).count()
    }

    /// Keep execution order. Protect against cycles without relying on the
    /// host recursion limit. A shared node cannot accept a per-owner edit.
    pub fn waits(&self, roots: &[String], shared: &HashSet<String>) -> Result<Vec<usize>, String> {
        enum Step<'a> {
            Visit(&'a str),
            Leave(usize),
        }
        let mut pending: Vec<_> = roots.iter().rev().map(|id| Step::Visit(id)).collect();
        let mut active = HashSet::new();
        let mut visited = HashSet::new();
        let mut result = vec![];
        while let Some(step) = pending.pop() {
            let id = match step {
                Step::Leave(i) => {
                    active.remove(&i);
                    continue;
                }
                Step::Visit(id) => id,
            };
            let Some(&i) = self.index.get(id) else {
                return Ok(vec![]);
            };
            let Some((_, disabled, _, children)) = self.rows.get(i) else {
                return Ok(vec![]);
            };
            if *disabled {
                continue;
            }
            if !active.insert(i) {
                return Err("cyclic GUI calls".into());
            }
            if shared.contains(id) || !visited.insert(i) {
                return Ok(vec![]);
            }
            pending.push(Step::Leave(i));
            if self.native(id, "00000242") {
                result.push(i)
            } else {
                pending.extend(children.iter().rev().map(|id| Step::Visit(id)))
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: &str, refs: &[&str]) -> Definition {
        (
            ("Param".into(), id.into()),
            refs.iter()
                .map(|s| ("".into(), "Param".into(), (*s).into()))
                .collect(),
        )
    }
    #[test]
    fn ambiguous_and_missing_ids_keep_children_and_unreachable_cycles_are_collected() {
        let nodes = [
            row("a", &["b"]),
            row("a", &["c"]),
            row("b", &[]),
            row("c", &[]),
            row("", &["d"]),
            row("d", &[]),
            row("e", &["f"]),
            row("f", &["e"]),
        ];
        assert_eq!(detached("", &[], &nodes), [6, 7]);
    }
    #[test]
    fn only_the_owning_library_can_keep_local_nodes() {
        let nodes = [row("a", &["b"]), row("b", &[]), row("c", &[])];
        let refs = [
            ("own".into(), "Param".into(), "a".into()),
            ("else".into(), "Param".into(), "c".into()),
        ];
        assert_eq!(detached("own", &refs, &nodes), [2]);
    }
    fn call(id: &str, children: &[&str]) -> Call {
        (
            id.into(),
            false,
            if children.is_empty() {
                vec!["00000242".into()]
            } else {
                vec![]
            },
            children.iter().map(|s| (*s).into()).collect(),
        )
    }
    #[test]
    fn nested_guard_preserves_order_and_refuses_shared_or_ambiguous_edits() {
        let graph = Calls::new(vec![call("1", &[]), call("2", &["3", "1"]), call("3", &[])]);
        let root = ["2".into()];
        assert_eq!(graph.waits(&root, &HashSet::new()).unwrap(), [2, 0]);
        assert!(graph
            .waits(&root, &HashSet::from(["3".into()]))
            .unwrap()
            .is_empty());
        let graph = Calls::new(vec![call("2", &[]), call("2", &[])]);
        assert!(graph.waits(&root, &HashSet::new()).unwrap().is_empty());
    }
    #[test]
    fn deep_graph_does_not_depend_on_python_recursion() {
        let mut rows: Vec<_> = (0..1000)
            .map(|i| call(&i.to_string(), &[&(i + 1).to_string()]))
            .collect();
        let root = ["0".into()];
        rows.push(call("1000", &[]));
        assert_eq!(
            Calls::new(rows.clone())
                .waits(&root, &HashSet::new())
                .unwrap(),
            [1000]
        );
        rows[1000] = call("1000", &["0"]);
        assert!(Calls::new(rows).waits(&root, &HashSet::new()).is_err());
    }
}
