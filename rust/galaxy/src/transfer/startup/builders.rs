//! Match constructor allocations to child publications. Cursor allocations
//! may precede the assignment to the named parent, so account for both paths.
use super::{
    art_order, ascii_json, binding_key, json, roster, tokens, Analysis, HashMap, HashSet, Value,
};

pub(super) struct Builder {
    pub name: String,
    pub members: Vec<String>,
    pub note: Option<String>,
}

impl Analysis<'_> {
    pub(super) fn builders(
        &self,
        mut guard: impl FnMut(&str, &str) -> Result<String, String>,
    ) -> Result<Vec<Builder>, String> {
        let mut origins = HashMap::new();
        let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
        for (field, role, owner) in &self.facts.owners {
            if role == "Dialog" {
                origins
                    .entry(field)
                    .and_modify(|p| *p = None)
                    .or_insert(Some(owner));
            } else if role == "Control" {
                children.entry(owner).or_default().push(field);
            }
        }
        let builders = self
            .graph
            .builders
            .iter()
            .map(|t| (&t.0, &t.1))
            .collect::<HashMap<_, _>>();
        let eligible = |p: &String, allow_closed: bool| {
            let cursor = origins.get(p).copied().flatten()?;
            if !cursor.starts_with('#')
                || p.contains('[')
                || !builders.contains_key(p)
                || self.graph.windows.iter().any(|(path, _)| path == p)
                || self.graph.private.contains(p)
                || self.facts.unbound.contains(p)
                || self.facts.unbound.contains(cursor)
            {
                return None;
            }
            if self
                .facts
                .effects
                .get(p)
                .is_none_or(|e| e.children && !(allow_closed && self.facts.closed.contains(p)))
            {
                return None;
            }
            let mut list = [p, cursor]
                .iter()
                .filter_map(|s| children.get(s.as_str()))
                .flatten()
                .copied()
                .collect::<Vec<_>>();
            list.sort_unstable();
            Some(list)
        };
        let approved = |path: &str, names: &[&str], mode: Option<&str>| {
            !names.is_empty()
                && names.iter().all(|n| {
                    self.supported.contains(n)
                        && self
                            .graph
                            .built
                            .get(*n)
                            .is_some_and(|(_, p, m)| p == path && mode.is_none_or(|s| s == m))
                })
        };
        let mut out = vec![];
        let mut eager = HashMap::new();
        for (path, members) in &self.facts.eager {
            eager
                .entry(path)
                .and_modify(|v| *v = None)
                .or_insert(Some(members));
        }
        for (path, _) in &self.graph.builders {
            let Some(members) = eager.get(path).copied().flatten() else {
                continue;
            };
            let Some(actual) = eligible(path, true) else {
                continue;
            };
            let mut names: Vec<_> = members.iter().map(String::as_str).collect();
            names.sort_unstable();
            if names != actual
                || names.iter().any(|n| n.contains('['))
                || names.windows(2).any(|p| p[0] == p[1])
                || !approved(path, &names, Some("Child"))
            {
                continue;
            }
            out.push(Builder {
                name: path.clone(),
                members: members.clone(),
                note: None,
            });
        }
        let matches = |actual: Vec<&str>, mut fields: Vec<String>| {
            fields.sort_unstable();
            actual == fields
        };
        for (path, slots, recipe) in &self.facts.projected {
            let Some(actual) = eligible(path, false) else {
                continue;
            };
            let members = roster::members(slots.iter().map(|s| s.0.as_str()));
            if !matches(
                actual,
                slots.iter().map(|s| s.0.replace("[i0]", "[]")).collect(),
            ) || !approved(path, &members, Some("Raw48"))
                || !roster::matches_projected(path, slots, self.report)
            {
                continue;
            }
            let digest = roster::projected_digest(path, recipe)?;
            let raw = ascii_json(&json!(slots));
            out.push(Builder {
                name: path.clone(),
                members: members.into_iter().map(str::to_string).collect(),
                note: Some(format!(
                    "FixedProjection50\tDialog\t{path}\t{raw}\t{digest}"
                )),
            });
        }
        let sizes = self.widths("Control");
        for (path, slots, recipe) in &self.facts.bounded {
            let Some(actual) = eligible(path, true) else {
                continue;
            };
            let members = roster::members(slots.iter().map(|s| s.0.as_str()));
            if !matches(
                actual,
                slots.iter().map(|s| s.0.replace("[i0]", "[]")).collect(),
            ) || !approved(path, &members, None)
                || !roster::matches_bounded(path, slots, self.report)
                || slots.iter().any(|(p, _, b, _)| {
                    p.contains("[i0]") && sizes.get(p.as_str()).is_none_or(|n| b >= n)
                })
            {
                continue;
            }
            let mut widths = Value::Object(Default::default());
            for &field in &members {
                if field.contains("[i0]") {
                    widths[field] = json!(sizes[field]);
                }
            }
            let source = recipe.join("\n");
            let mut original = tokens(&source)?;
            for i in 1..original.len() {
                if original[i - 1] == "DialogControlFadeTransparency" && original[i] == "(" {
                    original[i - 1] = "UMSX_Fade";
                }
            }
            let body = builders[path];
            if original != tokens(body)? {
                continue;
            }
            let code = guard(body, &binding_key(path, "Dialog"))?;
            let digest = art_order::fingerprint(&tokens(&code)?);
            let raw = ascii_json(&json!(slots));
            out.push(Builder {
                name: path.clone(),
                members: members.into_iter().map(str::to_string).collect(),
                note: Some(format!(
                    "FixedBounded50\tDialog\t{path}\t{raw}\t{digest}\t{}",
                    ascii_json(&widths)
                )),
            });
        }
        // Never allow two independent recipes to claim one allocation.
        let mut seen = HashSet::new();
        let mut conflicts = HashSet::new();
        for b in &out {
            if !seen.insert(b.name.clone()) {
                conflicts.insert(b.name.clone());
            }
        }
        out.retain(|b| !conflicts.contains(&b.name));
        Ok(out)
    }
}
