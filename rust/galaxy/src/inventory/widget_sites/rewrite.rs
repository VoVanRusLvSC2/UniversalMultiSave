//! Apply all edits against the original executable spans. A delayed parent
//! replaces a getter; it cannot swallow another registration or a slot stamp.
use super::{prefix, Assignments, Names, Sites, Syntax};
use crate::source::ScalarText;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub type DelayedParent = (String, usize, usize, usize, String);
#[derive(Default)]
pub struct Rewrite {
    pub edits: Sites,
    pub assignments: Assignments,
    pub calls: Sites,
    pub constructors: Sites,
    pub factories: HashSet<usize>,
    pub suffixes: Sites,
    pub delayed: Vec<DelayedParent>,
    pub scalars: Names,
}
impl Rewrite {
    pub fn render(
        mut self,
        syntax: &Syntax,
        source: &str,
        path: &str,
    ) -> Result<(String, Vec<String>), String> {
        let view = ScalarText::new(source);
        let len = source.chars().count();
        let mut counts = HashMap::new();
        for (name, kind, _) in &syntax.registrations {
            if kind == "Dialog" {
                *counts.entry(name).or_insert(0usize) += 1;
            }
        }
        let mut replacements = BTreeMap::new();
        let mut notes = vec![];
        let mut sites = self.assignments.sites;
        let claims = self.assignments.claims;
        for (owner, binding, start, end, handler) in self.delayed {
            if counts.get(&owner) != Some(&1)
                || !self.scalars.contains(&owner)
                || !claims
                    .get(&binding)
                    .is_some_and(|(_, text)| *text == prefix(&owner, "Dialog", &[]))
                || start >= end
                || end > len
                || view.slice(start, end) != "DialogLastCreated()"
            {
                continue;
            }
            let n = source[..view.byte(start)]
                .bytes()
                .filter(|b| *b == b'\n')
                .count()
                + 1;
            notes.push(format!("DelayedParent48\t{owner}\t{handler}\t{path}:{n}"));
            if replacements.insert(start, (end, owner)).is_some() {
                return Err("Conflicting delayed parent replacements".into());
            }
        }
        let bulk = self
            .calls
            .values()
            .any(|name| name == "DialogControlDestroyAll");
        sites.extend(self.calls);
        sites.extend(self.constructors);
        for (start, name) in sites {
            if start >= len || !source[view.byte(start)..].starts_with(&name) {
                return Err("Mismatched UI registration span".into());
            }
            let mut insertion = String::new();
            if let Some((end, stamp)) = claims.get(&start) {
                if *end <= start || *end > len || view.slice(end - 1, *end) != ")" {
                    return Err("Mismatched UI claim span".into());
                }
                self.edits.entry(*end).or_default().insert(0, ')');
                insertion += stamp;
            }
            insertion += "UMSL47_";
            self.edits.entry(start).or_default().push_str(&insertion);
        }
        let stamped = !self.suffixes.is_empty()
            || !claims.is_empty()
            || !self.assignments.branches.is_empty();
        for pos in self
            .factories
            .iter()
            .chain(self.suffixes.keys())
            .copied()
            .collect::<BTreeSet<_>>()
        {
            if pos == 0 || pos > len || view.slice(pos - 1, pos) != ";" {
                return Err("Mismatched UI factory or slot span".into());
            }
            let default = if self.factories.contains(&pos) {
                " UMSL47_DialogControlLastCreated();"
            } else {
                ""
            };
            let mut edit = self
                .assignments
                .branches
                .get(&pos)
                .map(String::as_str)
                .unwrap_or(default)
                .to_owned();
            if let Some(tail) = self.suffixes.get(&pos) {
                edit += tail;
            }
            self.edits.entry(pos).or_default().insert_str(0, &edit);
        }
        let mut result = String::with_capacity(source.len());
        for body in [
            galaxy!("WidgetIdentity"),
            if bulk {
                galaxy!("ClearDialogChildren48")
            } else {
                ""
            },
            if stamped { galaxy!("WidgetSlot") } else { "" },
        ] {
            result.push_str(body);
            result.push('\n');
        }
        let mut cursor = 0;
        for pos in self
            .edits
            .keys()
            .chain(replacements.keys())
            .copied()
            .collect::<BTreeSet<_>>()
        {
            if pos < cursor
                || pos > len
                || (self.edits.contains_key(&pos) && replacements.contains_key(&pos))
            {
                return Err("Overlapping UI registration and parent binding".into());
            }
            result.push_str(view.slice(cursor, pos));
            if let Some((end, owner)) = replacements.get(&pos) {
                result += owner;
                cursor = *end;
            } else {
                result += &self.edits[&pos];
                cursor = pos;
            }
        }
        result.push_str(&source[view.byte(cursor)..]);
        Ok((result, notes))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_edits_and_rejected_overlap() {
        let src = "// 🐝\nDialogLastCreated();";
        let syntax = Syntax {
            registrations: vec![("d".into(), "Dialog".into(), 5)],
            ..Default::default()
        };
        let mut edit = Rewrite::default();
        edit.assignments.sites.insert(5, "DialogLastCreated".into());
        edit.assignments
            .claims
            .insert(5, (24, prefix("d", "Dialog", &[])));
        let (code, _) = edit.render(&syntax, src, "library").unwrap();
        assert!(code.ends_with(",false,UMSL47_DialogLastCreated());"));
        let mut conflict = Rewrite::default();
        conflict.scalars.insert("d".into());
        conflict.delayed.push(("d".into(), 5, 5, 24, "run".into()));
        conflict
            .assignments
            .claims
            .insert(5, (24, prefix("d", "Dialog", &[])));
        conflict.edits.insert(6, "unexpected".into());
        assert!(conflict.render(&syntax, src, "library").is_err());
    }
}
