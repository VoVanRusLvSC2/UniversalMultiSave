//! Ownership and journal candidates for scalar UI factories. Names used in
//! another include must not be captured by this file's private registry.
use super::{builders::Loop, dimensions::Counts, Names};
use crate::{
    keys::binding_key,
    transfer::{profiles, Routes},
};
use std::collections::HashMap;

#[derive(Default)]
pub struct Candidates {
    pub scalar: Names,
    pub repeated: Names,
    pub has_window: bool,
}

impl Candidates {
    pub fn select(
        counts: &Counts,
        observed: &Routes,
        escaped: &Names,
        globals: &Names,
        others: &[String],
    ) -> Self {
        let mut out = Self::default();
        let mut outside = HashMap::new();
        for (path, kind) in observed {
            let Some(&count) = counts.get(path) else {
                continue;
            };
            if count == 0 || escaped.contains(path) {
                continue;
            }
            let root = path.split(['.', '[']).next().unwrap();
            // The include list can consist of isolated fragments. Keep the
            // conservative external-use check even when a fragment cannot parse.
            let referenced = *outside
                .entry(root)
                .or_insert_with(|| others.iter().any(|text| text.contains(root)));
            if referenced || escaped.contains(root) {
                continue;
            }
            if count == 1 || path.contains('[') {
                out.scalar.insert(path.clone());
            } else if globals.contains(path) {
                out.repeated.insert(path.clone());
            } else {
                continue;
            }
            out.has_window |= kind == "Dialog";
        }
        out
    }
}

pub struct Profile {
    pub native: String,
    pub writes: Names,
    pub baseline: Names,
}

pub struct Journal {
    pub owner: String,
    pub prefix: String,
    pub low: i64,
    pub high: i64,
    pub rows: Vec<(String, String)>,
}

pub struct Recipe {
    pub body: String,
    pub members: Vec<String>,
    pub fragments: Vec<Loop>,
    pub markers: Routes,
}
pub struct Scope {
    pub candidates: Names,
    pub observed: Routes,
    pub counts: Counts,
    pub assigned: Names,
    pub order: HashMap<String, usize>,
    pub profiles: HashMap<String, Profile>,
}
impl Scope {
    /// Stage all writes. An ambiguous member must leave both the factory
    /// and the marker table untouched for the fallback analyzer.
    pub fn journal(&mut self, data: &Journal) -> Option<Recipe> {
        let Journal {
            owner,
            prefix,
            low,
            high,
            rows,
        } = data;
        if !self.candidates.contains(owner)
            || self.counts.get(owner) != Some(&1)
            || self.observed.get(owner)? != "Dialog"
            || self.assigned.contains(owner)
            || owner == "i0"
            || rows.is_empty()
            || low >= high
        {
            return None;
        }
        let first = self.order.get(owner)?;
        let mut members = Vec::new();
        let mut markers = Routes::new();
        let mut fragments = Vec::new();
        for (field, call) in rows {
            if field == "i0" || self.order.get(field)? <= first {
                return None;
            }
            let path = format!("{field}[]");
            let profile = self.profiles.get(&path)?;
            let (kind, payload) = if call.contains("@artwork") {
                ("Image", "@artwork")
            } else {
                ("Label", "@caption")
            };
            let maker = format!("libNtve_gf_CreateDialogItem{kind}");
            if !self.candidates.contains(&path)
                || profile.native.strip_prefix("c_triggerControlType") != Some(kind)
                || !profile
                    .writes
                    .is_subset(&profiles::covered(kind, &[maker], &profile.baseline))
            {
                return None;
            }
            let target = format!("{field}[i0]");
            if markers.insert(target.clone(), payload.into()).is_some() {
                return None;
            }
            members.push(field.clone());
            let key = binding_key(&target, "Control");
            let slot = format!(r#""{key}"+"_"+IntToString(i0)"#);
            let factory = call
                .replace("@artwork", &format!("UMSL48_Artwork({slot})"))
                .replace("@caption", &format!("UMSL48_Caption({slot})"));
            let body = format!("{factory} {target}=DialogControlLastCreated();");
            fragments.push((path, owner.clone(), *low, *high, body));
        }
        let calls = fragments
            .iter()
            .map(|f| f.4.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let body = format!("int i0; {prefix} for(i0={low};i0<{high};i0+=1){{ {calls} }}");
        self.assigned.insert(owner.clone());
        Some(Recipe {
            body,
            members,
            fragments,
            markers,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escaped_record_is_not_a_private_dialog() {
        let counts = Counts::from([("cfg.panel".into(), 1), ("log".into(), 2)]);
        let observed = Routes::from([
            ("cfg.panel".into(), "Dialog".into()),
            ("log".into(), "Control".into()),
        ]);
        let out = Candidates::select(
            &counts,
            &observed,
            &Names::new(),
            &Names::from(["log".into()]),
            &["read(cfg);".into()],
        );
        assert!(out.scalar.is_empty());
        assert!(!out.has_window);
        assert!(out.repeated.contains("log"));
    }
    #[test]
    fn late_conflict_does_not_consume_the_owner() {
        let mut scope = Scope {
            candidates: Names::from(["panel".into(), "title[]".into()]),
            observed: Routes::from([("panel".into(), "Dialog".into())]),
            counts: Counts::from([("panel".into(), 1)]),
            assigned: Names::new(),
            order: HashMap::from([("panel".into(), 0), ("title".into(), 1)]),
            profiles: HashMap::from([(
                "title[]".into(),
                Profile {
                    native: "c_triggerControlTypeLabel".into(),
                    writes: Names::new(),
                    baseline: Names::new(),
                },
            )]),
        };
        let row = ("title".to_owned(), "Make(@caption);".to_owned());
        let mut input = Journal {
            owner: "panel".into(),
            low: 2,
            high: 4,
            prefix: "Create();".into(),
            rows: vec![row.clone(), row],
        };
        assert!(scope.journal(&input).is_none());
        input.rows.pop();
        let out = scope.journal(&input).unwrap();
        assert_eq!(out.markers["title[i0]"], "@caption");
        assert!(out.body.contains("i0=2;i0<4"));
        assert!(out.body.contains("UMSL48_Caption("));
        assert!(scope.journal(&input).is_none());
    }
}
