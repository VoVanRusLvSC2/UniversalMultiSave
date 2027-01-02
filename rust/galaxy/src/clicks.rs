//! Evidence shared by the UI compiler and the independent packed-map check.
//! Only the compiler sees the authored AST. The verifier derives the callback
//! bodies, subscriptions and continuation slots again from shipped tokens.
pub mod dispatch;
pub mod helpers;
pub mod packed;
mod selection;
#[cfg(test)]
mod tests;

use crate::transfer::{
    registry::subscriptions::{Events, Owners},
    Names, Routes,
};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

pub type Selection = (String, String, String, String, i64, i64, String, String);
#[derive(Default)]
pub struct Evidence {
    pub events: Events,
    pub listeners: HashMap<String, usize>,
    pub excluded: Vec<(String, String)>,
    pub local: Vec<(String, String, String)>,
    pub predicates: Vec<(String, String, String, String)>,
    pub selections: Vec<Selection>,
}

fn word(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c == '_' || c.is_alphanumeric())
}
fn decimal(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}
pub fn indexed_path(target: &str) -> String {
    let mut result = String::new();
    let mut axis = 0;
    let mut rest = target;
    while let Some((before, after)) = rest.split_once('[') {
        result.push_str(before);
        result.push('[');
        if let Some((index, next)) = after.split_once(']') {
            if word(index)
                || matches!(
                    index,
                    "EventPlayer()" | "IntLoopCurrent()" | "IntLoopCurrentDeprecated()"
                )
            {
                write!(result, "i{axis}]").unwrap();
                axis += 1;
                rest = next;
                continue;
            }
        }
        rest = after;
    }
    result.push_str(rest);
    result
}

fn counts<T: Ord>(rows: &[T]) -> BTreeMap<&T, usize> {
    let mut result = BTreeMap::new();
    for row in rows {
        *result.entry(row).or_default() += 1;
    }
    result
}
fn fixed_cell(target: &str) -> bool {
    target
        .strip_suffix(']')
        .and_then(|s| s.split_once('['))
        .is_some_and(|(base, i)| {
            decimal(i)
                && !base.is_empty()
                && base
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '.' | '_'))
        })
}

impl Evidence {
    pub fn describe(
        &self,
        triggers: &Routes,
        controls: &Names,
        projected: &Names,
        children: bool,
    ) -> Vec<String> {
        let mut out = vec![];
        let owners = Owners::from_triggers(triggers);
        let click = |f: &str| owners.listener(f, &self.listeners);
        let hover = |f: &str| {
            let id = owners.owner(f)?;
            let events = self.events.pointers.get(id)?;
            (!events.contains("Click")).then_some((id, events))
        };
        let literal = counts(&self.events.scalar);
        let locals = counts(&self.local);
        if children {
            // Both operand orders name the same direct field. Keep the
            // actual direction so a packed comparison must match the AST.
            for ((f, field), n) in counts(&self.events.reverse) {
                if field.contains('[') || !controls.contains(field) {
                    continue;
                }
                if let Some((id, event)) = hover(f) {
                    out.push(format!("ChildPointer50\tControl\t{field}\t{id}\t{f}\t{field}\t{n}\t{event}\tReverse"));
                } else if let Some(id) = click(f) {
                    out.push(format!(
                        "ChildReverseClick57\tControl\t{field}\t{id}\t{f}\t{field}\t{n}"
                    ));
                }
            }
            for ((f, field, slot), n) in &literal {
                if let Some((id, event)) =
                    hover(f).filter(|_| slot.is_empty() && controls.contains(field))
                {
                    out.push(format!("ChildPointer50\tControl\t{field}\t{id}\t{f}\t{field}\t{n}\t{event}\tForward"));
                }
            }
            for ((f, target, alias), n) in locals {
                if let Some(id) =
                    click(f).filter(|_| controls.contains(target) && !target.contains('['))
                {
                    out.push(format!(
                        "LocalClick49\tControl\t{target}\t{id}\t{f}\t{target}\t{n}\t{alias}"
                    ));
                }
            }
            for (category, subscriptions) in [
                ("ChildClick49", &self.listeners),
                ("ChildChecked49", self.events.checks.as_ref()),
                ("ChildSelection69", self.events.selections.as_ref()),
            ] {
                for ((f, field, slot), n) in &literal {
                    if let Some(id) = owners
                        .listener(f, subscriptions)
                        .filter(|_| slot.is_empty() && controls.contains(field))
                    {
                        out.push(format!(
                            "{category}\tControl\t{field}\t{id}\t{f}\t{field}\t{n}"
                        ));
                    }
                }
            }
            return out;
        }
        let forward = counts(&self.events.indexed);
        let reverse = counts(&self.events.reverse);
        let selected = |path: &str| controls.contains(path) && projected.contains(path);
        for (pairs, direction) in [(&forward, "Forward"), (&reverse, "Reverse")] {
            for ((f, target), n) in pairs {
                let path = indexed_path(target);
                if let Some((id, event)) = hover(f).filter(|_| selected(&path)) {
                    out.push(format!("ProjectedPointer49\tControl\t{path}\t{id}\t{f}\t{target}\t{n}\t{event}\t{direction}"));
                }
            }
        }
        for ((f, field, slot), n) in &literal {
            let (path, target) = if slot.is_empty() {
                if let Some((id, event)) = hover(f).filter(|_| selected(field)) {
                    out.push(format!("ProjectedPointer49\tControl\t{field}\t{id}\t{f}\t{field}\t{n}\t{event}\tForward"));
                }
                (field.clone(), field.clone())
            } else {
                (format!("{field}[i0]"), format!("{field}[{slot}]"))
            };
            if let Some(id) = click(f).filter(|_| controls.contains(&path)) {
                out.push(format!(
                    "ClickRoute48\tControl\t{path}\t{id}\t{f}\t{target}\t{n}"
                ));
            }
        }
        let excluded = counts(&self.excluded);
        for (pairs, category) in [
            (&forward, "IndexedClick49"),
            (&reverse, "ReverseClick49"),
            (&excluded, "ExcludedClick49"),
        ] {
            for ((f, target), n) in pairs {
                let path = indexed_path(target);
                if category == "IndexedClick49" && fixed_cell(target) {
                    continue;
                }
                if let Some(id) = click(f).filter(|_| projected.contains(&path)) {
                    out.push(format!(
                        "{category}\tControl\t{path}\t{id}\t{f}\t{target}\t{n}"
                    ));
                } else if category == "IndexedClick49" && selected(&path) {
                    // A change can have its own Checked subscription.
                    if let Some(id) = owners
                        .listener(f, self.events.checks.as_ref())
                        .filter(|id| !self.listeners.contains_key(*id))
                    {
                        out.push(format!(
                            "ProjectedChecked49\tControl\t{path}\t{id}\t{f}\t{target}\t{n}"
                        ));
                    }
                }
            }
        }
        for ((f, target, alias), n) in locals {
            let path = indexed_path(target);
            if let Some(id) = click(f).filter(|_| projected.contains(&path)) {
                out.push(format!(
                    "LocalClick49\tControl\t{path}\t{id}\t{f}\t{target}\t{n}\t{alias}"
                ));
            }
        }
        let helpers: HashMap<_, _> = self
            .predicates
            .iter()
            .map(|(f, p, c, a)| (f, (p, c, a)))
            .collect();
        for ((f, target), n) in forward {
            let Some(&(param, caller, arg)) = helpers.get(f) else {
                continue;
            };
            let path = indexed_path(target);
            if click(f).is_none()
                && projected.contains(&path)
                && target.ends_with(&format!("[{param}]"))
                && target.matches('[').count() == 1
            {
                if let Some(id) = click(caller) {
                    out.push(format!("PredicateClick49\tControl\t{path}\t{id}\t{f}\t{target}\t{n}\t{caller}\t{arg}"));
                }
            }
        }
        for (f, field, axis, dest, first, last, op, bound) in &self.selections {
            let path = format!("{field}[i0]");
            let Some(id) = click(f).filter(|_| controls.contains(&path)) else {
                continue;
            };
            if *first >= 0
                && last >= first
                && last - first < literal.len() as i64
                && (*first..=*last)
                    .all(|i| literal.contains_key(&(f.clone(), field.clone(), i.to_string())))
            {
                out.push(format!("ClickSelection48\tControl\t{path}\t{id}\t{f}\t{axis}\t{dest}\t{first}\t{last}\t{op}\t{bound}"));
            }
        }
        out
    }
}
