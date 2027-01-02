//! Resolve builder ownership once the child graph and trigger routes are final.
//! A constructor alone says nothing about whether an absent family may be
//! retired, or whether the trigger can produce a second generation.
pub mod records;
use super::{dialogs, startup::Pending, Names, Routes};
use crate::keys::binding_key;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Recover the complete lvalue from each publication in the linked builder.
/// A suffix is not an identity: two records can have the same member name.
/// Indexed writes require an axis proof and cannot use this scalar route.
pub fn published_members(words: &[&str]) -> Option<Vec<String>> {
    let mut result = Vec::new();
    for (eq, pair) in words.windows(2).enumerate() {
        if pair != ["=", "DialogControlLastCreated"] {
            continue;
        }
        if !words[eq + 2..].starts_with(&["(", ")", ";"]) {
            return None;
        }
        let mut start = eq.checked_sub(1)?;
        loop {
            let item = words[start];
            let token = crate::tokens(item).next()?.ok()?;
            if token.kind != crate::Kind::Name || token.text != item {
                return None;
            }
            if start == 0 || matches!(words[start - 1], ";" | "{" | "}") {
                break;
            }
            if words[start - 1] != "." {
                return None;
            }
            start = start.checked_sub(2)?;
        }
        result.push(words[start..eq].concat());
    }
    Some(result)
}

#[derive(Debug)]
pub enum Origin {
    Startup {
        trigger: String,
        scroll: Option<(String, String)>,
    },
    Retained {
        count: usize,
        presence: bool,
    },
}
pub struct Candidate {
    pub callback: String,
    pub members: Vec<String>,
    pub origin: Origin,
}

#[derive(Default)]
pub struct Graph {
    pub surfaces: Names,
    pub reserved: Names,
    pub private: Names,
    pub builders: Names,
    pub pending: Pending,
    pub isolated: Pending,
    pub controls: Routes,
    /// Native kind for a projected child whose only constructor is the parent.
    pub projected_kinds: Routes,
    /// Direct image children with checked color samples on every active seat.
    pub active_images: Names,
    /// Direct children with a per-player layout snapshot.
    pub positioned: Names,
    /// Native edit boxes with one direct child binding and a text seed.
    pub direct_edits: Names,
    pub retiring_captions: BTreeMap<String, records::captions::Retirement>,
    pub direct_lists: BTreeMap<String, records::lists::StaticList>,
    pub children: Routes,
    pub triggers: Routes,
    pub scroll: HashMap<String, (String, String)>,
    pub scroll_locals: Routes,
    pub imports: Names,
}
#[derive(Default)]
pub struct Output {
    pub surfaces: Vec<String>,
    pub families: Vec<String>,
    pub code: Vec<String>,
    pub notes: Vec<String>,
    pub checks: Vec<String>,
    pub edits: Vec<(usize, String)>,
    pub window_graph: bool,
}

impl Graph {
    fn surface(&mut self, path: &str, out: &mut Output) {
        if self.surfaces.is_empty() {
            if !out.window_graph {
                out.code.push(galaxy!("WindowGraph49").into());
                out.window_graph = true;
            }
            out.code.push(galaxy!("BuilderSurface50").into());
        }
        let key = binding_key(path, "Dialog");
        self.surfaces.insert(path.into());
        out.surfaces.push(path.into());
        out.checks.push(format!(
            r#"    if (!UMSF50_BuilderSurface("{key}",0,true)) {{ return false; }}"#
        ));
        out.notes
            .push(format!("BuilderSurface50\tDialog\t{path}\t{key}"));
    }

    /// Early ordinary builders and late isolated ones share the codec.
    /// The caller preserves declaration order when passing scalar fields.
    pub fn bind(&mut self, fields: &[String], isolated: bool, out: &mut Output) {
        for path in fields {
            let slots = if isolated {
                &self.isolated
            } else {
                &self.pending
            };
            if !slots.contains_key(path)
                || self.surfaces.contains(path)
                || self.reserved.contains(path)
                || !self.builders.contains(path)
            {
                continue;
            }
            self.surface(path, out);
            if isolated {
                let key = binding_key(path, "Dialog");
                out.notes
                    .push(format!("IsolatedBuilder50\tDialog\t{path}\t{key}"));
            }
        }
    }

    fn eligible(&self, path: &str, c: &Candidate, report: &[String]) -> Option<usize> {
        let callback = &c.callback;
        let members = &c.members;
        if members.is_empty()
            || self.private.contains(path)
            || self.imports.contains(callback)
            || self.imports.contains(path)
            || self.imports.contains("libNtve_gf_SetDialogItemColor")
        {
            return None;
        }
        let slot = if self.surfaces.contains(path) {
            self.pending.get(path)?
        } else {
            if self.reserved.contains(path)
                || path.contains('[')
                || !self.builders.contains(path)
                || matches!(
                    c.origin,
                    Origin::Retained {
                        presence: false,
                        ..
                    }
                )
            {
                return None;
            }
            self.isolated.get(path)?
        };
        // A report may have been refined since AST traversal. Check the
        // typed candidate's position against the current inventory, too.
        if !report
            .get(*slot)?
            .starts_with(&format!("Partial\tDialog\t{path}\t"))
        {
            return None;
        }
        let owner = |id: &str, name: &str, event: &str| {
            let proof =
                format!("Supported\ttrigger\t{id}\tSingle startup binding {name}, {event}.");
            !self.imports.contains(id)
                && !self.imports.contains(name)
                && self.triggers.get(id).is_some_and(|target| target == name)
                && report.iter().any(|r| r.starts_with(&proof))
        };
        match &c.origin {
            Origin::Startup { trigger, scroll } => {
                if !owner(trigger, callback, "TriggerAddEventMapInit") {
                    return None;
                }
                if let Some((worker, action)) = scroll {
                    let [child] = members.as_slice() else {
                        return None;
                    };
                    let (dialog, handler) = self.scroll.get(child)?;
                    if dialog != path
                        || action != handler
                        || !owner(worker, action, "no subscriptions")
                    {
                        return None;
                    }
                }
            }
            Origin::Retained { count, .. } => {
                if *count == 0 || self.imports.contains("UMSL47_HideDialog") {
                    return None;
                }
            }
        }
        Some(*slot)
    }

    pub fn certify(
        &mut self,
        candidates: &BTreeMap<String, Candidate>,
        report: &[String],
        out: &mut Output,
    ) {
        let mut supported = HashSet::new();
        let mut meters = HashSet::new();
        for row in report {
            let mut columns = row.split('\t');
            match (columns.next(), columns.next(), columns.next()) {
                (Some("Supported"), Some("Control"), Some(id)) => {
                    supported.insert(id);
                }
                (Some("RefreshMeter50"), Some("Control"), Some(id)) => {
                    meters.insert(id);
                }
                _ => {}
            }
        }
        let children: Names = self.controls.keys().cloned().collect();
        let mut counts = HashMap::new();
        for parent in self.controls.values() {
            *counts.entry(parent.clone()).or_insert(0usize) += 1;
        }
        let mut raw_installed = false;
        for (path, c) in candidates {
            let Some(slot) = self.eligible(path, c, report) else {
                continue;
            };
            let members = &c.members;
            let recurring = matches!(c.origin, Origin::Retained { .. });
            // Only a recurring history journal can discharge a provisional
            // meter. A startup window requires every child already verified.
            if counts.get(path) != Some(&members.len())
                || members.iter().collect::<HashSet<_>>().len() != members.len()
                || members.iter().any(|id| {
                    self.controls.get(id) != Some(path)
                        || self.children.get(id) != Some(path)
                        || (!supported.contains(id.as_str())
                            && !(recurring
                                && (meters.contains(id.as_str())
                                    || self
                                        .retiring_captions
                                        .get(path)
                                        .is_some_and(|c| c.child == *id))))
                        || self.imports.contains(id.split('.').next().unwrap())
                })
            {
                continue;
            }
            let retired = dialogs::retirement(
                vec![(path.clone(), members.clone())],
                &children,
                &self.imports,
                &Routes::new(),
                false,
            );
            if !retired.owners.contains(path) {
                continue;
            }
            out.code.extend(retired.code);
            out.notes.extend(retired.notes);
            if !self.surfaces.contains(path) {
                self.surface(path, out);
            }
            if out.families.is_empty() {
                out.code.push(galaxy!("ConditionalChild50").into());
            }
            self.private.insert(path.clone());
            out.families.push(path.clone());
            let key = binding_key(path, "Dialog");
            for child in members {
                let ck = binding_key(child, "Control");
                if let Some(kind) = self.projected_kinds.get(child) {
                    if !raw_installed {
                        out.code.push(galaxy!("ConditionalRaw57").into());
                        raw_installed = true;
                    }
                    out.checks.push(format!(
                        r#"    if (!UMSF57_ConditionalRaw("{key}","{ck}",{kind})) {{ return false; }}"#
                    ));
                } else {
                    out.checks.push(format!(
                        r#"    if (!UMSF50_ConditionalChild("{key}","{ck}")) {{ return false; }}"#
                    ));
                }
            }
            let (tag, owner, verdict) = match &c.origin {
                Origin::Startup { trigger, scroll } => {
                    if let Some((worker, action)) = scroll {
                        out.notes.push(format!(
                            "ScrollWindow50\t{path}\t{}\t{trigger}\t{worker}\t{action}",
                            members[0]
                        ));
                    }
                    ("ConditionalWindow50",trigger.clone(),format!("Supported\tDialog\t{path}\tConditional startup dialog. Explicit absence, ordered children, trigger ownership and mapped visibility checked."))
                }
                Origin::Retained { count, presence } => {
                    let tag = if *presence {
                        "PresenceWindow50"
                    } else {
                        "RetainedWindow50"
                    };
                    (tag,count.to_string(),format!("Partial\tDialog\t{path}\tRetained dialog. Future family retirement checked. Previous instance history unverified."))
                }
            };
            out.edits.push((slot, verdict));
            out.notes.push(format!(
                "{tag}\tDialog\t{path}\t{}\t{owner}\t{}",
                c.callback,
                members.join(",")
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_order_is_qualified_and_rejects_non_scalar_writes() {
        let read = |s: &str| {
            let words = crate::tokens(s)
                .map(|t| t.unwrap().text)
                .collect::<Vec<_>>();
            published_members(&words)
        };
        let fields =
            read("left.a.x=DialogControlLastCreated(); right.a.x=DialogControlLastCreated();")
                .unwrap();
        assert_eq!(fields, ["left.a.x", "right.a.x"]);
        assert_ne!(fields, ["right.a.x", "left.a.x"]);
        assert_eq!(
            read("Paint(DialogControlLastCreated()); x=DialogControlLastCreated();").unwrap(),
            ["x"]
        );
        for source in [
            "a[i].x=DialogControlLastCreated();",
            "a=b=DialogControlLastCreated();",
            "x=DialogControlLastCreated()+1;",
            "x=DialogControlLastCreated(1);",
        ] {
            assert!(read(source).is_none(), "{source}");
        }
    }

    fn family() -> (Graph, BTreeMap<String, Candidate>, Vec<String>) {
        let path = "menu";
        let graph = Graph {
            builders: Names::from([path.into()]),
            isolated: HashMap::from([(path.into(), 0)]),
            children: Routes::from([("last".into(), path.into()), ("first".into(), path.into())]),
            controls: Routes::from([("last".into(), path.into()), ("first".into(), path.into())]),
            triggers: Routes::from([("init".into(), "Setup".into())]),
            ..Graph::default()
        };
        let sites = BTreeMap::from([(
            path.into(),
            Candidate {
                callback: "Setup".into(),
                members: vec!["last".into(), "first".into()],
                origin: Origin::Startup {
                    trigger: "init".into(),
                    scroll: None,
                },
            },
        )]);
        let report = vec![
            "Partial\tDialog\tmenu\tAST isolated UI lifetime, live properties only".into(),
            "Supported\tControl\tfirst\tVerified".into(),
            "Supported\tControl\tlast\tVerified".into(),
            "Supported\ttrigger\tinit\tSingle startup binding Setup, TriggerAddEventMapInit."
                .into(),
        ];
        (graph, sites, report)
    }

    #[test]
    fn certify_all_siblings_in_creation_order_once() {
        let (mut graph, sites, report) = family();
        let mut out = Output::default();
        graph.certify(&sites, &report, &mut out);
        graph.certify(&sites, &report, &mut out);
        graph.bind(&["menu".into()], true, &mut out);
        assert_eq!(out.families, ["menu"]);
        assert_eq!(out.surfaces, ["menu"]);
        assert_eq!(out.edits.len(), 1);
        assert!(out.edits[0].1.starts_with("Supported\tDialog\tmenu\t"));
        assert_eq!(out.checks.len(), 3);
        assert!(out
            .notes
            .last()
            .unwrap()
            .ends_with("Setup\tinit\tlast,first"));
        assert!(out.code[0].contains("UMSX_DialogDestroy(menu)"));
    }

    #[test]
    fn orphan_changing_owner_or_stale_claim_keeps_live_only_route() {
        for case in 0..10 {
            let (mut graph, mut sites, mut report) = family();
            let site = sites.get_mut("menu").unwrap();
            match case {
                0 => {
                    graph.controls.insert("alias".into(), "menu".into());
                }
                1 => {
                    graph.children.insert("last".into(), "peer".into());
                }
                2 => {
                    graph.imports.insert("last".into());
                }
                3 => {
                    graph.triggers.clear();
                }
                4 => {
                    site.members[0] = "first".into();
                }
                5 => {
                    report[0] = report[1].clone();
                }
                6 => {
                    report[1] = "RefreshMeter50\tControl\tfirst\tmenu".into();
                }
                7 => {
                    graph.reserved.insert("menu".into());
                }
                8 => {
                    site.origin = Origin::Retained {
                        count: 0,
                        presence: true,
                    };
                }
                _ => {
                    report.pop();
                }
            }
            let mut out = Output::default();
            graph.certify(&sites, &report, &mut out);
            assert!(out.edits.is_empty() && out.code.is_empty() && out.notes.is_empty());
            assert!(graph.private.is_empty() && graph.surfaces.is_empty());
        }
    }

    #[test]
    fn retained_visibility_requires_separate_history_proof() {
        let (mut graph, mut sites, report) = family();
        sites.get_mut("menu").unwrap().origin = Origin::Retained {
            count: 2,
            presence: true,
        };
        let mut out = Output::default();
        graph.certify(&sites, &report, &mut out);
        assert_eq!(out.edits.len(), 1);
        assert!(out.edits[0].1.starts_with("Partial\tDialog\tmenu\t"));
        assert!(out.notes.last().unwrap().starts_with("PresenceWindow50\t"));
    }
}
