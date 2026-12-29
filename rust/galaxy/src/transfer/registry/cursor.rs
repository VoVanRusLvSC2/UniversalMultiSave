//! Control cursor evidence joins at the publication site, never by the
//! name of the last matching constructor or the enclosing map.
use super::Sites;
use crate::transfer::Names;
use std::collections::{HashMap, HashSet};

pub enum External<'a> {
    Symbols(Names),
    Source(&'a str),
}
impl External<'_> {
    fn contains(&self, symbol: &str) -> bool {
        match self {
            Self::Symbols(names) => names.contains(symbol),
            Self::Source(text) => text.contains(symbol),
        }
    }
}

pub struct Candidate {
    pub site: usize,
    pub kind: String,
    pub symbols: Names,
}
impl Candidate {
    fn private(&self, external: &External) -> bool {
        self.symbols.iter().all(|symbol| !external.contains(symbol))
    }
}
#[derive(Default)]
pub struct Flow {
    pub sites: Sites,
    pub pending: Vec<Candidate>,
    pub known: Vec<usize>,
    pub origins: HashSet<usize>,
    pub required: HashSet<usize>,
    pub guarded: Names,
}
impl Flow {
    /// A guarded split builder may resolve a missing parent later. An
    /// unrelated marker for another site of the same field is insufficient.
    pub fn classify(&self, external: &External) -> Result<(Vec<usize>, Names), String> {
        let mut rejected = Names::new();
        let mut candidates = HashSet::new();
        let mut claims = vec![0usize; self.sites.len()];
        for &idx in &self.known {
            *claims.get_mut(idx).ok_or("invalid raw control site")? += 1;
        }
        for item in &self.pending {
            let (field, role, owner) = self
                .sites
                .get(item.site)
                .ok_or("invalid pending control site")?;
            claims[item.site] += 1;
            candidates.insert(field);
            let root = field.split(['.', '[']).next().unwrap();
            let guarded = self.guarded.contains(field)
                && self.origins.contains(&item.site)
                && self.required.contains(&item.site);
            if role != "Control"
                || (owner == "?" && !guarded)
                || external.contains(root)
                || !item.private(external)
            {
                rejected.insert(field.clone());
            }
        }
        for ((field, role, _), count) in self.sites.iter().zip(claims) {
            if candidates.contains(field) && (role != "Control" || count != 1) {
                rejected.insert(field.clone());
            }
        }
        let mut accepted: Vec<_> = self
            .pending
            .iter()
            .enumerate()
            .filter_map(|(i, row)| (!rejected.contains(&self.sites[row.site].0)).then_some(i))
            .collect();
        accepted.sort_by_key(|i| self.pending[*i].site);
        Ok((accepted, rejected))
    }
}

pub fn list_kind(kind: &str) -> bool {
    matches!(
        kind,
        "c_triggerControlTypeListBox" | "c_triggerControlTypePulldown"
    )
}

pub struct Prefix {
    pub source: Candidate,
    pub labels: Vec<String>,
    pub selected: i32,
    pub offset: usize,
}

/// Only drop writes which a single private constructor will replay. If two
/// sites can publish the same handle, neither supplies a reliable prefix.
pub fn prefixes(
    sites: &Sites,
    registrations: Vec<String>,
    candidates: &Names,
    lists: Vec<Prefix>,
    external: &External,
) -> Result<HashMap<String, Vec<String>>, String> {
    let mut counts = HashMap::new();
    for field in registrations {
        *counts.entry(field).or_insert(0usize) += 1;
    }
    let mut result = HashMap::new();
    let mut seen = Names::new();
    for Prefix {
        source,
        mut labels,
        selected,
        offset,
    } in lists
    {
        let (field, role, _) = sites
            .get(source.site)
            .ok_or("Invalid list constructor site")?;
        if !seen.insert(field.clone()) {
            result.remove(field);
            continue;
        }
        let base = field.split(['.', '[']).next().unwrap();
        if role != "Control"
            || offset == 0
            || !list_kind(&source.kind)
            || !candidates.contains(field)
            || counts.get(field) != Some(&1)
            || external.contains(base)
            || !source.private(external)
            || selected < 0
            || selected as usize > labels.len()
        {
            continue;
        }
        if selected != 0 {
            labels.push(selected.to_string());
        }
        if offset <= labels.len() {
            labels.truncate(offset);
            result.insert(field.clone(), labels);
        }
    }
    Ok(result)
}

#[test]
fn list_writes_require_private_unambiguous_constructors() {
    let compute = |count: usize, limit: usize, other: &str| {
        let sites = vec![("x.items".into(), "Control".into(), "d".into())];
        let entries = (0..count)
            .map(|_| Prefix {
                source: Candidate {
                    site: 0,
                    kind: "c_triggerControlTypeListBox".into(),
                    symbols: Names::from(["make".into()]),
                },
                labels: vec!["".into(), "two".into()],
                selected: 2,
                offset: limit,
            })
            .collect();
        prefixes(
            &sites,
            vec!["x.items".into()],
            &Names::from(["x.items".into()]),
            entries,
            &External::Source(other),
        )
        .unwrap()
    };
    assert_eq!(compute(1, 3, "")["x.items"], ["", "two", "2"]);
    assert_eq!(compute(1, 1, "")["x.items"], [""]);
    assert!(compute(2, 1, "").is_empty());
    assert!(compute(1, 4, "").is_empty());
    assert!(compute(1, 2, "make()").is_empty());
    assert!(compute(1, 2, "escape(x)").is_empty());
}

pub type Types = Vec<(usize, String)>;
#[derive(Default)]
pub struct Additions {
    pub types: Types,
    pub lists: Vec<(String, usize)>,
}

pub fn registered(
    sites: &Sites,
    lists: &[Candidate],
    dispatch: &[Candidate],
    external: &External,
) -> Result<Additions, String> {
    let mut out = Additions::default();
    // A type can be recorded per site, but a replay journal belongs to
    // exactly one constructor. Never pick the last recipe by field name.
    let mut counts = HashMap::new();
    for (name, role, _) in sites {
        if role == "Control" {
            *counts.entry(name).or_insert(0usize) += 1;
        }
    }
    let mut candidates = HashMap::new();
    for candidate in lists {
        *candidates.entry(candidate.site).or_insert(0usize) += 1;
    }
    for (i, candidate) in lists.iter().enumerate() {
        if candidate.private(external) {
            let name = &sites.get(candidate.site).ok_or("invalid list site")?.0;
            out.types.push((candidate.site, candidate.kind.clone()));
            if counts.get(name) == Some(&1)
                && candidates[&candidate.site] == 1
                && list_kind(&candidate.kind)
            {
                out.lists.push((name.clone(), i));
            }
        }
    }
    out.types.extend(
        dispatch
            .iter()
            .filter(|item| item.private(external))
            .map(|item| (item.site, item.kind.clone())),
    );
    Ok(out)
}

#[test]
fn list_type_evidence_does_not_authorize_ambiguous_journals() {
    let site = ("w.options".to_owned(), "Control".to_owned(), "w".to_owned());
    let make = |site| Candidate {
        site,
        kind: "c_triggerControlTypePulldown".into(),
        symbols: Names::new(),
    };
    let resolve = |sites, lists: Vec<Candidate>| {
        registered(&sites, &lists, &[], &External::Source("")).unwrap()
    };
    let only = resolve(vec![site.clone()], vec![make(0)]);
    assert_eq!(only.lists, [("w.options".to_owned(), 0)]);
    let ambiguous = resolve(vec![site.clone(), site.clone()], vec![make(0), make(1)]);
    assert_eq!(ambiguous.types.len(), 2);
    assert!(ambiguous.lists.is_empty());
    assert!(resolve(vec![site.clone(), site.clone()], vec![make(0)])
        .lists
        .is_empty());
    assert!(resolve(vec![site], vec![make(0), make(0)]).lists.is_empty());
}

#[derive(Default)]
pub struct Workers {
    pub borrowed: Names,
    pub invalid: Names,
    pub destroyed: Names,
    pub records: Vec<(String, Vec<String>)>,
}

impl Workers {
    /// Build the unique site index once. Anonymous callbacks can only
    /// publish an extra type if exactly one writer issued the constructor.
    pub fn select(&self, sites: &Sites) -> (Vec<usize>, Types) {
        let mut unique = HashMap::new();
        for (i, (field, role, _)) in sites.iter().enumerate() {
            if role == "Control" {
                unique
                    .entry(field)
                    .and_modify(|v| *v = None)
                    .or_insert(Some(i));
            }
        }
        let mut selected = vec![];
        let mut extras = vec![];
        for (i, (field, makers)) in self.records.iter().enumerate() {
            if !self.borrowed.contains(field)
                || self.invalid.contains(field)
                || self.destroyed.contains(field)
            {
                continue;
            }
            selected.push(i);
            let Some(site) = unique.get(field).copied().flatten() else {
                continue;
            };
            let [maker] = makers.as_slice() else { continue };
            if let Some(kind @ ("Label" | "Button" | "Image")) =
                maker.strip_prefix("libNtve_gf_CreateDialogItem")
            {
                extras.push((site, format!("c_triggerControlType{kind}")));
            }
        }
        (selected, extras)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guarded_origin_must_cover_the_same_site() {
        let mut flow = Flow {
            sites: vec![
                ("x".into(), "Control".into(), "?".into()),
                ("x".into(), "Control".into(), "parent".into()),
            ],
            pending: vec![Candidate {
                site: 0,
                kind: "Button".into(),
                symbols: Names::from(["make".into()]),
            }],
            guarded: Names::from(["x".into()]),
            required: HashSet::from([0]),
            origins: HashSet::from([1]),
            known: vec![1],
        };
        let admitted = |f: &Flow, s: &str| !f.classify(&External::Source(s)).unwrap().0.is_empty();
        assert!(!admitted(&flow, ""));
        flow.origins.insert(0);
        assert!(admitted(&flow, ""));
        assert!(!admitted(&flow, "make()"));
        flow.known.push(1);
        assert!(!admitted(&flow, ""));
    }
}
