//! Resolve constructors only if all consumers can follow a replacement ID.
//! Edges carry AST allocation indices, never transient SC2 handles.
use super::{Axes, Names, Routes};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub type Edge = (usize, String);
pub type Fixed = BTreeMap<Edge, (String, usize)>;
pub type Link = (
    usize,
    String,
    Option<Vec<String>>,
    (Vec<usize>, Vec<String>),
);
pub type Sites = Vec<(String, String)>;
pub type Dimensions = HashMap<String, Axes>;
const METER: &str = "c_triggerControlTypeProgressBar";

#[derive(Default)]
pub struct Graph {
    pub sites: Sites,
    pub owners: Routes,
    pub paths: Routes,
    pub dimensions: Dimensions,
    pub links: Vec<Link>,
}

fn width(axes: &Axes) -> Option<usize> {
    let [(name, size)] = axes.as_slice() else {
        return None;
    };
    if name != "i0" || !size.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    size.parse().ok().filter(|n| *n > 0)
}

impl Graph {
    pub(super) fn counts(&self, controls_only: bool) -> HashMap<&str, usize> {
        let mut counts = HashMap::new();
        for (name, kind) in &self.sites {
            if !controls_only || kind == "Control" {
                *counts.entry(name.as_str()).or_default() += 1;
            }
        }
        counts
    }
    fn field(&self, index: usize) -> Option<&String> {
        self.paths.get(&self.sites.get(index)?.0)
    }
    pub fn fixed(&self, eligible: &Names, edges: Vec<(usize, String, String)>) -> Fixed {
        let counts = self.counts(true);
        let mut slots = HashMap::new();
        for (site, kind, axes, (_, copies)) in &self.links {
            let Some([literal]) = axes.as_deref() else {
                continue;
            };
            let Some((name, _)) = self.sites.get(*site) else {
                continue;
            };
            if kind != METER
                || !copies.is_empty()
                || !eligible.contains(name)
                || !literal.bytes().all(|c| c.is_ascii_digit())
            {
                continue;
            }
            let Some(size) = self
                .field(*site)
                .and_then(|path| self.dimensions.get(path))
                .and_then(width)
            else {
                continue;
            };
            if let Some(index) = literal.parse::<usize>().ok().filter(|i| *i < size) {
                slots.insert(name, (literal, index));
            }
        }
        let mut fixed = Fixed::new();
        for (site, target, literal) in edges {
            let Some((child, _)) = self.sites.get(site) else {
                continue;
            };
            if counts.get(child.as_str()) != Some(&1) || counts.get(target.as_str()) != Some(&1) {
                continue;
            }
            let (meter, scalar) = if slots.contains_key(child) {
                (child, &target)
            } else {
                (&target, child)
            };
            let (Some((cell, index)), Some(meter), Some(scalar)) = (
                slots.get(meter),
                self.paths.get(meter),
                self.paths.get(scalar),
            ) else {
                continue;
            };
            if **cell == literal
                && self.dimensions.get(scalar).is_some_and(Vec::is_empty)
                && self.owners[meter] == self.owners[scalar]
            {
                fixed.insert((site, target), (meter.clone(), *index));
            }
        }
        fixed
    }
}

#[derive(Default)]
pub struct Constraints {
    pub named: HashSet<Edge>,
    pub anchors: Vec<Edge>,
    pub fixed: Fixed,
    pub selected: Routes,
    pub builders: Names,
}

impl Graph {
    fn eligible(
        &self,
        c: &Constraints,
        anchors: &[&String],
        link: &Link,
    ) -> Option<(String, BTreeSet<String>)> {
        let (site, kind, axes, (children, copies)) = link;
        let (name, role) = self.sites.get(*site)?;
        let path = self.paths.get(name)?;
        let parent = self.owners.get(path)?;
        let dims = self.dimensions.get(path)?;
        // A scalar anchor has no selectors. A selected cell must retain
        // a complete tuple of selectors for the owner's dimensions.
        let scalar = dims.is_empty()
            && !children.is_empty()
            && copies.is_empty()
            && path.split('.').all(|part| {
                !part.is_empty()
                    && part.chars().enumerate().all(|(i, ch)| {
                        ch == '_' || ch.is_alphabetic() || i > 0 && ch.is_ascii_digit()
                    })
            });
        if role != "Control"
            || c.builders.contains(parent)
            || (children.is_empty() && copies.is_empty())
            || (!scalar && axes.as_ref().map(Vec::len) != Some(dims.len()))
            || copies.iter().any(|dest| c.selected.get(dest) != Some(path))
        {
            return None;
        }
        let mut dependencies = BTreeSet::new();
        for &index in children {
            let other = self.field(index)?;
            let child = self.dimensions.get(other)?;
            let edge = (index, name.clone());
            let named = c.named.contains(&edge);
            if dims != child
                && !c.fixed.contains_key(&edge)
                && !(named && width(child).is_some() && width(dims).is_some())
            {
                return None;
            }
            if self.owners.get(other)? != parent && !named {
                return None;
            }
            dependencies.insert(other.clone());
        }
        for &anchor in anchors {
            let other = self.paths.get(anchor)?;
            if self.owners.get(other)? != parent
                || (self.dimensions.get(other)? != dims
                    && !c.fixed.contains_key(&(*site, anchor.clone())))
            {
                return None;
            }
        }
        if kind == METER
            && !dims.is_empty()
            && self.dimensions.get(parent).is_none_or(Vec::is_empty)
            && !c.fixed.values().any(|(meter, _)| meter == path)
        {
            return None;
        }
        Some((path.clone(), dependencies))
    }

    pub fn resolve(&self, c: &Constraints, mut raw: Routes) -> Routes {
        let counts = self.counts(false);
        let mut by_site: HashMap<usize, Vec<&String>> = HashMap::new();
        for (site, host) in &c.anchors {
            by_site.entry(*site).or_default().push(host);
        }
        // Reverse adjacency avoids rescanning every unresolved path for each
        // depth of a long anchor chain. Unseeded cycles stay unresolved.
        let mut needed = HashMap::new();
        let mut parents: HashMap<String, Vec<String>> = HashMap::new();
        let mut ready = Vec::new();
        for link in &self.links {
            let Some((name, _)) = self.sites.get(link.0) else {
                continue;
            };
            if counts.get(name.as_str()) != Some(&1) {
                continue;
            }
            let anchors = by_site.get(&link.0).map_or(&[][..], Vec::as_slice);
            let Some((path, deps)) = self.eligible(c, anchors, link) else {
                continue;
            };
            let mut count = 0usize;
            for child in deps {
                if !raw.contains_key(&child) {
                    parents.entry(child).or_default().push(path.clone());
                    count += 1;
                }
            }
            if count == 0 {
                ready.push(path.clone());
            }
            needed.insert(path, (count, &link.1));
        }
        while let Some(path) = ready.pop() {
            let Some((0, kind)) = needed.remove(&path) else {
                continue;
            };
            raw.insert(path.clone(), kind.clone());
            for parent in parents.remove(&path).into_iter().flatten() {
                if let Some((count, _)) = needed.get_mut(&parent) {
                    *count -= 1;
                    if *count == 0 {
                        ready.push(parent)
                    }
                }
            }
        }
        // A provisional scalar label cannot survive rejection of its fixed
        // progress bar host. Propagate that withdrawal through fixed edges.
        let mut children: HashMap<&String, Vec<&String>> = HashMap::new();
        let mut missing = Vec::new();
        for (site, target) in c.fixed.keys() {
            if let (Some(child), Some(host)) = (self.field(*site), self.paths.get(target)) {
                children.entry(host).or_default().push(child);
                if !raw.contains_key(host) {
                    missing.push(host);
                }
            }
        }
        while let Some(host) = missing.pop() {
            for child in children.remove(host).into_iter().flatten() {
                if raw.remove(child).is_some() {
                    missing.push(child);
                }
            }
        }
        raw
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_chains_require_a_proven_leaf_and_writers_must_be_unique() {
        let mut graph = Graph::default();
        for i in 0..2048 {
            let field = format!("item{i}");
            graph.sites.push((field.clone(), "Control".into()));
            graph.paths.insert(field.clone(), field.clone());
            graph.dimensions.insert(field.clone(), vec![]);
            graph.owners.insert(field, "window".into());
            graph
                .links
                .push((i, "image".into(), None, (vec![(i + 1) % 2048], vec![])));
        }
        let c = Constraints::default();
        assert!(graph.resolve(&c, Routes::new()).is_empty());
        graph.links.pop();
        let seed = Routes::from([("item2047".into(), "image".into())]);
        assert_eq!(graph.resolve(&c, seed.clone()).len(), 2048);
        graph.sites.push(graph.sites[1023].clone());
        assert_eq!(graph.resolve(&c, seed).len(), 1024);
    }
}
