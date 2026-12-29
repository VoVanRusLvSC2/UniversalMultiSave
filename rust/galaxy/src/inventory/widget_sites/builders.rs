//! Bind parent and child constructors as a unit. The parsed plan can
//! include candidates with no live registration, or multiple equivalent
//! writers. Their evidence must match the slots in the actual field layout.
use super::{
    dimensions::{Cells, Counts},
    fragment::Fragment,
    Names,
};
use crate::{
    inventory::factories::{Body, Cell, Recipe},
    transfer::{registry::layout::declaration, Routes},
};
use std::collections::{BTreeSet, HashMap};

pub type Repeated = (String, usize, String, Vec<(String, String)>);
pub type Loop = (String, String, i64, i64, String);
type Slots<'a> = HashMap<&'a String, &'a std::collections::BTreeMap<String, usize>>;
#[derive(Default)]
pub struct Builders {
    pub controls: HashMap<String, (String, String)>,
    pub windows: Routes,
    pub registered: Vec<(String, Vec<String>)>,
    pub repeated: Vec<Repeated>,
    pub loops: Names,
    pub repairs: Vec<Loop>,
}
#[derive(Default)]
pub struct Scope {
    pub counts: Counts,
    pub observed: Routes,
    pub eligible: Names,
    pub candidates: Names,
    pub borrowed: Names,
    pub workers: Names,
    pub slots: Cells,
}
#[derive(Default)]
pub struct Output {
    pub recipes: Vec<Recipe>,
    pub equivalent: Vec<(String, usize)>,
    pub repairs: Vec<Loop>,
}
pub(super) fn single(name: &str, owner: &str, source: String, members: Vec<String>) -> Recipe {
    Recipe {
        name: name.into(),
        owner: owner.into(),
        body: Body::Single(source),
        members,
    }
}
pub(super) fn fragment(required: Vec<String>, indexed: bool) -> Fragment {
    let indexed = if indexed {
        required.iter().cloned().collect()
    } else {
        Names::new()
    };
    Fragment {
        required,
        indexed,
        ..Default::default()
    }
}

impl Builders {
    pub fn bind<E>(
        &self,
        scope: &Scope,
        mut project: impl FnMut(Fragment, &str) -> Result<Option<String>, E>,
    ) -> Result<Output, E> {
        let mut result = Output::default();
        let slots: Slots = scope
            .slots
            .iter()
            .map(|(name, rows)| (name, rows))
            .collect();
        self.indexed(scope, &slots, &mut project, &mut result)?;
        self.repeated(scope, &mut project, &mut result)?;
        self.registered(scope, &slots, &mut project, &mut result)?;
        Ok(result)
    }

    fn indexed<E>(
        &self,
        scope: &Scope,
        slots: &Slots<'_>,
        project: &mut impl FnMut(Fragment, &str) -> Result<Option<String>, E>,
        result: &mut Output,
    ) -> Result<(), E> {
        let registered: HashMap<_, _> = self.registered.iter().map(|(k, v)| (k, v)).collect();
        'families: for (owner, windows) in &scope.slots {
            if !scope.observed.get(owner).is_some_and(|k| k == "Dialog") {
                continue;
            }
            let mut claimed = Names::new();
            let mut parents = vec![];
            let mut children: HashMap<String, Vec<Cell>> = HashMap::new();
            let mut order = vec![];
            for (window, writers) in windows {
                let Some((&members, initial)) =
                    registered.get(window).zip(self.windows.get(window))
                else {
                    continue;
                };
                if *writers != 1 || members.is_empty() {
                    continue;
                }
                let mut required = vec![owner.clone()];
                for target in members {
                    let name = declaration(target);
                    if !claimed.insert(target.clone())
                        || !scope.candidates.contains(&name)
                        || scope.borrowed.contains(&name)
                        || !scope
                            .observed
                            .get(&name)
                            .is_some_and(|kind| kind == "Control")
                        || (target != &name
                            && !slots
                                .get(&name)
                                .is_some_and(|cells| cells.contains_key(target)))
                        || !self
                            .controls
                            .get(target)
                            .is_some_and(|(host, _)| host == window)
                    {
                        continue 'families;
                    }
                    required.push(name);
                }
                let Some(body) = project(fragment(required.clone(), true), initial)? else {
                    continue 'families;
                };
                parents.push(Cell {
                    target: window.clone(),
                    window: None,
                    source: body,
                });
                for (target, name) in members.iter().zip(required.into_iter().skip(1)) {
                    let Some(source) =
                        project(fragment(vec![name.clone()], true), &self.controls[target].1)?
                    else {
                        continue 'families;
                    };
                    if !children.contains_key(&name) {
                        order.push(name.clone());
                    }
                    children.entry(name).or_default().push(Cell {
                        target: target.clone(),
                        window: Some(window.clone()),
                        source,
                    });
                }
            }
            // Every cell has already been checked against its slot and
            // claimed exactly once. Equal cardinality now proves completeness.
            if parents.is_empty()
                || children
                    .iter()
                    .any(|(name, body)| body.len() != slots.get(name).map_or(1, |s| s.len()))
            {
                continue;
            }
            result.recipes.push(Recipe {
                name: owner.clone(),
                owner: String::new(),
                body: Body::Indexed(parents),
                members: order.clone(),
            });
            for name in order {
                let body = Body::Indexed(children.remove(&name).unwrap());
                result.recipes.push(Recipe {
                    name,
                    owner: owner.clone(),
                    body,
                    members: vec![],
                });
            }
        }
        Ok(())
    }
    fn repeated<E>(
        &self,
        scope: &Scope,
        project: &mut impl FnMut(Fragment, &str) -> Result<Option<String>, E>,
        result: &mut Output,
    ) -> Result<(), E> {
        'families: for (owner, count, initial, children) in &self.repeated {
            let members: Vec<_> = children.iter().map(|(name, _)| name.clone()).collect();
            if !scope.observed.get(owner).is_some_and(|k| k == "Dialog")
                || members
                    .iter()
                    .any(|key| !scope.observed.get(key).is_some_and(|k| k == "Control"))
            {
                continue;
            }
            let required = std::iter::once(owner)
                .chain(&members)
                .cloned()
                .collect::<Vec<_>>();
            if required
                .iter()
                .any(|key| !scope.eligible.contains(key) || scope.counts.get(key) != Some(count))
            {
                continue;
            }
            let Some(body) = project(fragment(required, false), initial)? else {
                continue;
            };
            let mut family = vec![single(owner, "", body, members)];
            for (key, code) in children {
                let Some(child) = project(fragment(vec![key.clone()], false), code)? else {
                    continue 'families;
                };
                family.push(single(key, owner, child, vec![]));
            }
            result.equivalent.push((owner.clone(), *count));
            result.recipes.extend(family);
        }
        Ok(())
    }

    fn registered<E>(
        &self,
        scope: &Scope,
        slots: &Slots<'_>,
        project: &mut impl FnMut(Fragment, &str) -> Result<Option<String>, E>,
        result: &mut Output,
    ) -> Result<(), E> {
        for (owner, targets) in &self.registered {
            let Some(initial) = self.windows.get(owner) else {
                continue;
            };
            if !scope.candidates.contains(owner)
                || !scope.observed.get(owner).is_some_and(|k| k == "Dialog")
            {
                continue;
            }
            let members: Vec<_> = targets.iter().map(|name| declaration(name)).collect();
            let mut writes = HashMap::<&String, usize>::new();
            for member in &members {
                *writes.entry(member).or_default() += 1;
            }
            if writes.iter().any(|(name, count)| {
                scope.counts.get(*name) != Some(count)
                    || !scope.candidates.contains(*name)
                    || !scope.observed.get(*name).is_some_and(|k| k == "Control")
            }) {
                continue;
            }
            let mut indexed = Names::new();
            let mut indexed_repairs = vec![];
            let exact: Names = targets.iter().cloned().collect();
            'indexed: for name in members.iter().collect::<BTreeSet<_>>() {
                let Some(cells) = slots.get(name) else {
                    continue;
                };
                if cells.keys().any(|v| !exact.contains(v)) {
                    continue;
                }
                let mut bodies = vec![];
                for target in cells.keys() {
                    let Some((parent, code)) = self.controls.get(target) else {
                        continue 'indexed;
                    };
                    if parent != owner {
                        continue 'indexed;
                    }
                    let Some(source) = project(fragment(vec![name.clone()], true), code)? else {
                        continue 'indexed;
                    };
                    bodies.push(Cell {
                        target: target.clone(),
                        window: None,
                        source,
                    });
                }
                indexed.insert(name.clone());
                indexed_repairs.push(Recipe {
                    name: name.clone(),
                    owner: owner.clone(),
                    body: Body::Indexed(bodies),
                    members: vec![],
                });
            }
            let bounded = self.loops.contains(owner);
            if members.iter().any(|name| scope.borrowed.contains(name))
                && (!bounded || !scope.borrowed.is_disjoint(&indexed))
            {
                continue;
            }
            let required = std::iter::once(owner).chain(&members).cloned().collect();
            let query = Fragment {
                required,
                indexed: indexed.clone(),
                bounded,
                borrowed: scope.borrowed.clone(),
                layered: false,
            };
            let Some(body) = project(query, initial)? else {
                continue;
            };
            result
                .recipes
                .push(single(owner, "", body, members.clone()));
            if bounded {
                for (name, parent, lo, hi, code) in &self.repairs {
                    if parent != owner
                        || !members.contains(name)
                        || indexed.contains(name)
                        || (scope.borrowed.contains(name) && !scope.workers.contains(name))
                    {
                        continue;
                    }
                    let query = Fragment {
                        required: vec![name.clone()],
                        bounded: true,
                        ..Default::default()
                    };
                    if let Some(text) = project(query, code)? {
                        result
                            .repairs
                            .push((name.clone(), parent.clone(), *lo, *hi, text));
                    }
                }
            }
            result.recipes.extend(indexed_repairs);
            for name in members {
                if let Some((parent, code)) = self.controls.get(&name) {
                    if parent == owner {
                        if let Some(text) = project(fragment(vec![name.clone()], false), code)? {
                            result.recipes.push(single(&name, owner, text, vec![]));
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn scope() -> Scope {
        Scope {
            observed: Routes::from([
                ("w[]".into(), "Dialog".into()),
                ("c[]".into(), "Control".into()),
            ]),
            candidates: Names::from(["w[]".into(), "c[]".into()]),
            slots: ["w", "c"]
                .into_iter()
                .map(|key| {
                    (
                        format!("{key}[]"),
                        (0..2).map(|i| (format!("{key}[{i}]"), 1)).collect(),
                    )
                })
                .collect(),
            ..Default::default()
        }
    }
    #[test]
    fn refuse_crossed_missing_or_borrowed_children() {
        let mut builders = Builders::default();
        for index in 0..2 {
            let window = format!("w[{index}]");
            let child = format!("c[{index}]");
            builders.windows.insert(window.clone(), "create".into());
            builders
                .registered
                .push((window.clone(), vec![child.clone()]));
            builders.controls.insert(child, (window, "child".into()));
        }
        let query = |builders: &Builders, s: &Scope| {
            builders
                .bind(s, |_, code| Ok::<_, ()>(Some(code.into())))
                .unwrap()
                .recipes
                .len()
        };
        let mut inputs = scope();
        assert_eq!(query(&builders, &inputs), 2);
        inputs.borrowed.insert("c[]".into());
        assert_eq!(query(&builders, &inputs), 0);
        inputs.borrowed.clear();
        builders.controls.get_mut("c[1]").unwrap().0 = "w[0]".into();
        assert_eq!(query(&builders, &inputs), 0);
        builders.controls.remove("c[1]");
        assert_eq!(query(&builders, &inputs), 0);
    }
    #[test]
    fn one_failed_repair_rejects_all_equivalent_writers() {
        let builders = Builders {
            repeated: vec![(
                "w[]".into(),
                2,
                "window".into(),
                vec![("c[]".into(), "bad".into())],
            )],
            ..Default::default()
        };
        let mut inputs = scope();
        inputs.eligible = inputs.candidates.clone();
        inputs.counts = Counts::from([("w[]".into(), 2), ("c[]".into(), 2)]);
        let result = builders
            .bind(&inputs, |_, code| {
                Ok::<_, ()>((code != "bad").then(|| code.to_string()))
            })
            .unwrap();
        assert!(result.recipes.is_empty() && result.equivalent.is_empty());
    }
}
