//! Late controls of a literal dialog cell cannot be initial children. They
//! may not exist at a checkpoint yet. Bind separate constructors to the
//! existing owner slot and keep the AST order for sibling repair.
use super::{fragment, Additions, Body, Cell, Fragment, Recipe, Scope, Site};
use crate::{
    inventory::widget_sites::{diagnostics::Function, Syntax},
    transfer::{registry::layout::declaration, Names},
};
use std::collections::{BTreeMap, HashMap, HashSet};

/// A literal parent is distinct from a selector into the child's axes.
/// Keep unresolved selectors in the evidence so they cannot disappear
/// from the writer count.
pub type OwnerCell = (String, String, Option<String>);

pub struct Evidence<'a> {
    pub syntax: &'a Syntax,
    pub functions: &'a [Function],
    pub unbound: &'a Names,
    pub delayed: &'a [Site],
    pub owner_cells: &'a [OwnerCell],
}

impl Evidence<'_> {
    pub fn bind<E>(
        &self,
        scope: &Scope,
        recipes: &[Recipe],
        mut project: impl FnMut(Fragment, &str) -> Result<Option<String>, E>,
    ) -> Result<Additions, E> {
        let mut extra = Additions::default();
        let occupied: Names = recipes.iter().map(|r| r.name.clone()).collect();
        let mut by_parent = BTreeMap::<_, Vec<_>>::new();
        for row in self.delayed {
            if row.0.contains('[') && !occupied.contains(&declaration(&row.1)) {
                by_parent.entry(declaration(&row.0)).or_default().push(row);
            }
        }
        for host in recipes.iter().filter(|r| r.owner.is_empty()) {
            let Some(mut rows) = by_parent.remove(&host.name) else {
                continue;
            };
            let Body::Indexed(windows) = &host.body else {
                continue;
            };
            if self.unbound.contains(&host.name) {
                continue;
            }
            rows.sort_by_key(|r| r.2);
            if !self.complete(scope, host, windows, &rows) {
                continue;
            }
            // Reparse every fragment before publishing any of them. A failed
            // sibling must not leave the rest of the stack partially owned.
            let mut cells = BTreeMap::<String, Vec<Cell>>::new();
            for (window, target, _, code) in rows {
                let name = declaration(target);
                let Some(source) = project(fragment(vec![name.clone()], true), code)? else {
                    cells.clear();
                    break;
                };
                cells.entry(name).or_default().push(Cell {
                    target: target.clone(),
                    window: Some(window.clone()),
                    source,
                });
            }
            for (name, cells) in cells {
                extra.members.push((host.name.clone(), name.clone()));
                extra.controls.push(Recipe {
                    name,
                    owner: host.name.clone(),
                    body: Body::Indexed(cells),
                    members: vec![],
                });
            }
        }
        Ok(extra)
    }

    fn complete(&self, scope: &Scope, host: &Recipe, windows: &[Cell], rows: &[&Site]) -> bool {
        let mut callers = HashMap::new();
        let mut targets = HashSet::new();
        let mut writers = HashSet::new();
        let mut counts = HashMap::<_, usize>::new();
        for &(window, target, pos, _) in rows {
            let name = declaration(target);
            // A set of covered indices alone cannot distinguish swapped cells.
            if target != &name
                && !self.syntax.literals.iter().any(|(field, index, at)| {
                    field == &name
                        && at == pos
                        && name.replacen("[]", &format!("[{index}]"), 1) == *target
                })
            {
                return false;
            }
            if !scope.candidates.contains(&name)
                || scope.borrowed.contains(&name)
                || !scope.observed.get(&name).is_some_and(|k| k == "Control")
                || !windows.iter().any(|w| w.target == *window)
                || !targets.insert(target)
                || !writers.insert((name.clone(), *pos))
            {
                return false;
            }
            // Interleaving two callbacks would make insertion order dynamic.
            let Some((start, _, _)) = self.functions.iter().find(|(a, b, _)| a <= pos && pos < b)
            else {
                return false;
            };
            if callers
                .insert(window, start)
                .is_some_and(|prev| prev != start)
            {
                return false;
            }
            *counts.entry(name).or_default() += 1;
        }
        // A label array can also serve independent scalar windows. Only
        // separate cells when every writer has a distinct, bounded index.
        let mut live = HashMap::<_, usize>::new();
        for (name, count) in &counts {
            if name.contains('[') {
                let Some((_, slots)) = scope.slots.iter().find(|r| r.0 == *name) else {
                    return false;
                };
                if scope.counts.get(name) != Some(&slots.len())
                    || slots.values().any(|n| *n != 1)
                    || slots.keys().filter(|k| targets.contains(*k)).count() != *count
                {
                    return false;
                }
                live.insert(name.clone(), slots.len() - *count);
            } else if scope.counts.get(name) != Some(count) {
                return false;
            }
        }
        let mut other = live.clone();
        for (name, kind, pos) in &self.syntax.registrations {
            if !counts.contains_key(name) {
                continue;
            }
            if kind != "Control" {
                return false;
            }
            if writers.remove(&(name.clone(), *pos)) {
                continue;
            }
            let Some(n) = other.get_mut(name) else {
                return false;
            };
            if *n == 0 {
                return false;
            }
            *n -= 1;
        }
        // Dynamic constructors excluded by Recovery are still present in the
        // ownership table. Do not lose their position among known siblings.
        let mut siblings = HashMap::<_, usize>::new();
        for (name, kind, owner) in &self.syntax.owners {
            if kind != "Control" {
                continue;
            }
            if let Some(n) = counts.get_mut(name) {
                if owner == &host.name {
                    if *n == 0 {
                        return false;
                    }
                    *n -= 1;
                } else {
                    let Some(n) = live.get_mut(name) else {
                        return false;
                    };
                    if *n == 0 || owner.is_empty() || owner.contains(['[', '?']) {
                        return false;
                    }
                    *n -= 1;
                }
            } else if owner == &host.name && !host.members.contains(name) {
                *siblings.entry(name).or_default() += 1;
            }
        }
        // A dynamic label on dialog[1] cannot affect the layer order on
        // dialog[2]. Separate those windows only when *every* extra writer
        // has a proven literal parent and that parent has its own recipe.
        // Never use an ordinal, a missing axis or an unbuilt cell as proof.
        if !siblings.is_empty() {
            for (name, owner, cell) in self.owner_cells {
                if owner != &host.name {
                    continue;
                }
                let Some(count) = siblings.get_mut(name) else {
                    continue;
                };
                let Some(cell) = cell else {
                    return false;
                };
                if *count == 0
                    || callers.contains_key(cell)
                    || !windows.iter().any(|w| w.target == *cell)
                {
                    return false;
                }
                *count -= 1;
            }
        }
        writers.is_empty()
            && counts
                .values()
                .chain(live.values())
                .chain(other.values())
                .chain(siblings.values())
                .all(|n| *n == 0)
    }
}

/// Keep non-replayable cells in a mixed control array on their original
/// dynamic keys. Parked frame bindings may still hold those exact keys.
pub fn preserve_live_keys(
    syntax: &Syntax,
    literal: &HashMap<String, Names>,
    state: &mut super::super::State,
    claims: &mut super::super::Claims,
) -> Result<(), String> {
    for (name, index, at) in &syntax.literals {
        let Some(cells) = literal.get(name) else {
            continue;
        };
        if state.observed.get(name).map(String::as_str) != Some("Control") {
            continue;
        }
        let target = name.replacen("[]", &format!("[{index}]"), 1);
        if cells.contains(&target) {
            continue;
        }
        let (_, prefix) = claims
            .get_mut(at)
            .ok_or_else(|| format!("Missing literal control claim for {target}"))?;
        *prefix = super::super::prefix(name, "Control", std::slice::from_ref(index));
        state.claimed.insert(name.clone());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::factories::Factories;

    #[test]
    fn preserve_only_the_nonfactory_keys_for_parked_references() {
        use crate::inventory::widget_sites::{address, Claims, State};
        let syntax = Syntax {
            literals: vec![
                ("labels[]".into(), "1".into(), 10),
                ("labels[]".into(), "3".into(), 30),
            ],
            ..Syntax::default()
        };
        let mut state = State::default();
        state.observed.insert("labels[]".into(), "Control".into());
        let mut claims = Claims::from([(10, (12, "old".into())), (30, (32, "literal".into()))]);
        let cells = HashMap::from([("labels[]".into(), Names::from(["labels[3]".into()]))]);
        preserve_live_keys(&syntax, &cells, &mut state, &mut claims).unwrap();
        assert!(state.claimed.contains("labels[]"));
        assert_eq!(claims[&30].1, "literal");
        assert!(claims[&10]
            .1
            .contains(&address("labels[]", "Control", &["1".into()])));
    }

    fn bind(change: impl FnMut(&mut Syntax, &mut Vec<Site>)) -> Vec<(String, String)> {
        bind_with_extra(None, change)
    }

    fn bind_with_extra(
        other: Option<&str>,
        mut change: impl FnMut(&mut Syntax, &mut Vec<Site>),
    ) -> Vec<(String, String)> {
        let mut scope = Scope::default();
        for (name, count) in [("art[]", 2), ("hit", 1)] {
            scope.observed.insert(name.into(), "Control".into());
            scope.candidates.insert(name.into());
            scope.counts.insert(name.into(), count);
        }
        scope.slots.push((
            "art[]".into(),
            [("art[1]".into(), 1), ("art[2]".into(), 1)]
                .into_iter()
                .collect(),
        ));
        let mut syntax = Syntax::default();
        let mut rows = vec![];
        for (pos, target) in [(12, "art[1]"), (15, "art[2]"), (22, "hit")] {
            let field = declaration(target);
            if let Some((_, index)) = target.split_once('[') {
                syntax
                    .literals
                    .push((field.clone(), index.trim_end_matches(']').into(), pos));
            }
            syntax
                .owners
                .push((field.clone(), "Control".into(), "ui[]".into()));
            syntax.registrations.push((field, "Control".into(), pos));
            rows.push(("ui[2]".into(), target.into(), pos, "make".into()));
        }
        if let Some(owner) = other {
            scope.counts.insert("art[]".into(), 3);
            scope.slots[0].1.insert("art[4]".into(), 1);
            syntax.literals.push(("art[]".into(), "4".into(), 45));
            syntax
                .registrations
                .push(("art[]".into(), "Control".into(), 45));
            syntax
                .owners
                .push(("art[]".into(), "Control".into(), owner.into()));
        }
        change(&mut syntax, &mut rows);
        let mut recipes = vec![Recipe {
            name: "ui[]".into(),
            owner: String::new(),
            members: vec![],
            body: Body::Indexed(vec![Cell {
                target: "ui[2]".into(),
                window: None,
                source: "window".into(),
            }]),
        }];
        let bound = Evidence {
            syntax: &syntax,
            functions: &[(1, 30, "A".into()), (31, 40, "B".into())],
            unbound: &Names::new(),
            delayed: &rows,
            owner_cells: &[],
        }
        .bind(&scope, &recipes, |_, s| {
            Ok::<_, ()>((s == "make").then(|| s.to_owned()))
        })
        .unwrap();
        for (_, child) in bound.members {
            recipes[0].members.push(child);
        }
        recipes.extend(bound.controls);
        let fields = Names::from(["ui[i0]".into(), "art[i0]".into(), "hit".into()]);
        let generated = Factories::build(&recipes, &fields, &Names::new(), &Names::new()).unwrap();
        generated
            .code
            .into_iter()
            .skip(1)
            .map(|(name, (owner, _))| (name, owner))
            .collect()
    }

    #[test]
    fn late_cells_follow_the_literal_host() {
        assert_eq!(
            bind(|_, _| {}),
            ["art[1]", "art[2]", "hit"].map(|name| (name.to_string(), "ui[2]".to_string()))
        );
    }

    #[test]
    fn cross_parent_cells_require_a_separate_scalar_owner() {
        assert_eq!(bind_with_extra(Some("local"), |_, _| {}), bind(|_, _| {}));
        for owner in ["ui[]", "other[]", "?", ""] {
            assert!(bind_with_extra(Some(owner), |_, _| {}).is_empty());
        }
    }
    #[test]
    fn incomplete_layer_sets_do_not_publish_any_recipes() {
        assert!(bind(|_, r| {
            r.pop();
        })
        .is_empty());
        assert!(bind(|_, r| r[0].0 = "ui[0]".into()).is_empty());
        assert!(bind(|_, r| r[0].1 = "art[3]".into()).is_empty());
        assert!(bind(|_, r| {
            r[0].1 = "art[2]".into();
            r[1].1 = "art[1]".into();
        })
        .is_empty());
        assert!(bind(|_, r| r[0].2 += 1).is_empty());
        assert!(bind(|_, r| r[1].3.clear()).is_empty());
        assert!(bind(|s, r| {
            r[2].2 = 32;
            s.registrations[2].2 = 32;
        })
        .is_empty());
        assert!(bind(|s, _| s
            .owners
            .push(("extra".into(), "Control".into(), "ui[]".into())))
        .is_empty());
    }
}
