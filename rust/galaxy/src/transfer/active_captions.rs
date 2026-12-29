//! Split a trailing family of active-player labels from its window builder.
//! A family owns one control per label. Each seat in a label array aliases
//! that control, so all sibling masks must agree before the first allocation.
use super::{
    shared_factory::{emit, Constructor, Parent, Recipe},
    shared_routes::Setters,
};
use std::collections::{HashMap, HashSet, VecDeque};

type Names = HashSet<String>;
pub type Edge = (String, String, String);
pub type Group = (String, String, String, Vec<String>, Vec<(String, Setters)>);

/// Only a permanent, unambiguous callback can propagate startup ownership.
/// Orphan cycles and subscribed callbacks do not seed the queue.
pub fn dispatched(
    edges: Vec<Edge>,
    startup: Names,
    permanent: HashMap<String, String>,
    excluded: Names,
) -> Names {
    let mut incoming = HashMap::new();
    for (handle, callback, caller) in edges {
        if [&handle, &callback, &caller]
            .into_iter()
            .any(|id| excluded.contains(id))
            || permanent.get(&handle) != Some(&callback)
        {
            continue;
        }
        incoming
            .entry(callback)
            .and_modify(|v| *v = None)
            .or_insert(Some(caller));
    }
    let mut next = HashMap::<_, Vec<_>>::new();
    let mut queue = VecDeque::new();
    for (callback, parent) in incoming {
        let Some(parent) = parent else { continue };
        if parent.is_empty() && startup.contains(&callback) {
            queue.push_back(callback);
        } else if !parent.is_empty() && !startup.contains(&callback) {
            next.entry(parent).or_default().push(callback);
        }
    }
    let mut proven = Names::new();
    while let Some(callback) = queue.pop_front() {
        if let Some(children) = next.remove(&callback) {
            queue.extend(children)
        }
        proven.insert(callback);
    }
    proven
}

pub struct Window {
    pub count: usize,
    pub writes: Vec<String>,
    pub escapes: Vec<String>,
    pub builder: String,
}
#[derive(Default)]
pub struct Evidence {
    pub windows: HashMap<String, Window>,
    pub anchors: HashMap<String, String>,
    pub widths: HashMap<String, usize>,
    pub startup: Names,
    pub excluded: Names,
    pub retained: bool,
    pub claimed: Names,
    pub pending: Names,
}
pub struct Family {
    pub parent: String,
    pub anchor: String,
    pub trimmed: String,
    pub labels: Vec<(String, Recipe)>,
    pub report: Vec<String>,
}

impl Evidence {
    pub fn split(&mut self, group: Group) -> Option<Family> {
        let (parent, anchor, callback, suffix, labels) = group;
        let window = self.windows.get(&parent)?;
        let safe_hide = self.retained && window.escapes == ["UMSL47_HideDialog"];
        if window.count != 1
            || (!window.escapes.is_empty() && !safe_hide)
            || window
                .writes
                .iter()
                .any(|w| !matches!(w.as_str(), "DialogSetVisible" | "DialogSetImageVisible"))
            || self.anchors.get(&anchor) != Some(&parent)
            || !self.startup.contains(&callback)
            || self.excluded.contains(&parent)
            || self.claimed.contains(&parent)
            || !self.pending.contains(&parent)
            || suffix.is_empty()
            || suffix.iter().any(|s| s.trim().is_empty())
        {
            return None;
        }
        let trimmed = window
            .builder
            .trim_end()
            .strip_suffix(&suffix.join("\n    "))?
            .trim_end();
        if trimmed.is_empty() {
            return None;
        }
        let first = format!("{}[i0]", labels.first()?.0);
        let width = *self.widths.get(&first)?;
        if !(2..=30).contains(&width) {
            return None;
        }
        let mut paths = Names::new();
        for (name, _) in &labels {
            let path = format!("{name}[i0]");
            if self.excluded.contains(name)
                || self.claimed.contains(&path)
                || self.widths.get(&path) != Some(&width)
                || !paths.insert(path)
            {
                return None;
            }
        }
        let mut report = Vec::new();
        let mut output = Vec::new();
        for (name, setters) in labels {
            let path = format!("{name}[i0]");
            let ctor = Constructor {
                name: "DialogControlCreate".into(),
                args: vec!["c_triggerControlTypeLabel".into()],
                setters,
            };
            let recipe = emit(
                &path,
                "Control",
                ctor,
                Some(Parent::Attached {
                    path: &parent,
                    first: &first,
                }),
            );
            report.extend([
                format!(
                    "SharedUI\tControl\t{path}\tActive seat aliases. Static constructor available."
                ),
                format!(
                    "SharedFactory\tControl\t{path}\t{parent}\t{}",
                    recipe.function
                ),
                format!("SharedOwnerCheck\tControl\t{path}\t{parent}"),
                format!("ActiveCaption50\tControl\t{path}\t{parent}\t{anchor}\t{width}"),
                format!("SharedSeatCaption50\tControl\t{path}\t{parent}"),
            ]);
            output.push((path, recipe));
        }
        self.claimed.extend(paths);
        self.pending.remove(&parent);
        Some(Family {
            parent,
            anchor,
            trimmed: trimmed.to_owned(),
            labels: output,
            report,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_unique_path_from_a_proven_root_propagates() {
        let mut permanent = HashMap::new();
        let mut edges = Vec::new();
        for (i, (callback, caller)) in [
            ("boot", ""),
            ("ok", "boot"),
            ("cycle", "other"),
            ("other", "cycle"),
            ("dup", "ok"),
            ("dup", "boot"),
            ("child", "dup"),
        ]
        .into_iter()
        .enumerate()
        {
            permanent.insert(i.to_string(), callback.to_string());
            edges.push((i.to_string(), callback.into(), caller.into()));
        }
        assert_eq!(
            dispatched(edges, Names::from(["boot".into()]), permanent, Names::new()),
            Names::from(["boot".into(), "ok".into()])
        );
    }
}
