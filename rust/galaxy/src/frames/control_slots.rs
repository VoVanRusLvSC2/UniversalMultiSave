//! Distinguish borrowed dialog controls from ordinary integer locals. A cell
//! may be reused across steps only when its saved value identifies one origin.
use super::{
    allocation::{Active, Allocation, Lines},
    planning::Slots,
};
use crate::{
    liveness::{after_wait, locals::Pair},
    tokens, Kind,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub type Bindings = HashMap<String, String>;
pub type Cell = (String, String, String);
pub type Steps = BTreeMap<String, Vec<usize>>;
pub type Explicit = Vec<(u32, String, String)>;

#[derive(Default)]
pub struct Registry {
    candidates: BTreeSet<String>,
    invalid: HashSet<String>,
    pub shadowed: BTreeSet<String>,
}

fn symbol(name: &str) -> bool {
    let mut stream = tokens(name);
    matches!(stream.next(),Some(Ok(t)) if t.kind==Kind::Name && t.text==name)
        && stream.next().is_none()
}

fn names(source: &str) -> Result<BTreeSet<String>, String> {
    let mut result = BTreeSet::new();
    for token in tokens(source) {
        let t = token.map_err(|e| e.to_string())?;
        if t.kind == Kind::Name {
            result.insert(t.text.into());
        }
    }
    Ok(result)
}

pub struct Query {
    pub variables: BTreeSet<String>,
    pub controls: Vec<String>,
    pub hidden: BTreeSet<String>,
}

impl Registry {
    pub fn record(&mut self, field: String, role: &str) {
        if role != "Control" {
            self.invalid.insert(field);
        } else if symbol(&field) {
            self.candidates.insert(field);
        }
    }

    pub fn reject(&mut self, fields: Vec<String>) {
        self.invalid.extend(fields);
    }

    pub fn controls(&self) -> impl Iterator<Item = &String> {
        self.candidates
            .iter()
            .filter(|n| !self.invalid.contains(*n))
    }

    pub fn query(
        &self,
        actions: &str,
        declarations: &str,
        initial: &str,
        data: &[Pair],
        explicit: &HashSet<String>,
    ) -> Result<Option<Query>, String> {
        if self.candidates.is_empty() || !actions.contains("Dialog") {
            return Ok(None);
        }
        let assigned = names(initial)?;
        let variables: BTreeSet<_> = data
            .iter()
            .filter(|(kind, name)| {
                kind == "int"
                    && symbol(name)
                    && !assigned.contains(name)
                    && !explicit.contains(name)
            })
            .map(|(_, n)| n.clone())
            .collect();
        if variables.is_empty() {
            return Ok(None);
        }
        let mut hidden = names(declarations)?;
        let controls: Vec<_> = self
            .controls()
            .filter(|name| !hidden.contains(*name) && actions.contains(*name))
            .cloned()
            .collect();
        if controls.is_empty() {
            return Ok(None);
        }
        hidden.extend(self.shadowed.iter().cloned());
        Ok(Some(Query {
            variables,
            controls,
            hidden,
        }))
    }
}

/// Keep every value at an unknown boundary. For known boundaries only clear
/// consumed control handles. Bank barriers still need the other arguments.
pub fn park(plan: &mut Allocation, slots: &Slots, actions: &str, bank: &Lines) {
    if slots.handles.is_empty()
        || !plan.active.is_empty()
        || (slots.lines.is_empty() && bank.is_empty())
    {
        return;
    }
    let Ok(live) = after_wait(actions) else {
        return;
    };
    for pc in 1..=slots.count {
        let at = bank
            .get(&pc)
            .or_else(|| slots.lines.get(&pc))
            .and_then(|line| live.get(line));
        let mut values = plan.fields.clone();
        if let Some(names) = at {
            for (name, _) in &mut values {
                if slots.handles.contains(name)
                    && !names.contains(name)
                    && !slots
                        .required
                        .get(&pc)
                        .is_some_and(|required| required.contains(name))
                {
                    *name = "0".into();
                }
            }
        }
        plan.active.insert(pc, values);
    }
}

pub fn steps(cells: &[Cell], active: &Active, count: usize) -> Steps {
    let mut out = Steps::new();
    if cells.is_empty() || active.len() != count || !active.keys().copied().eq(1..=count) {
        return out;
    }
    let mut ambiguous = HashSet::new();
    for (variable, cell, field) in cells {
        let mut live = vec![];
        for (&pc, values) in active {
            let mut writes = values.iter().filter(|(_, slot)| slot == cell);
            match (writes.next(), writes.next()) {
                (Some((value, _)), None) if value == variable => live.push(pc),
                (Some((value, _)), None) if value == "0" => (),
                _ => {
                    live.clear();
                    break;
                }
            }
        }
        // A field with multiple live aliases cannot prove one scroll destination.
        if !live.is_empty() && out.insert(field.clone(), live).is_some() {
            ambiguous.insert(field);
        }
    }
    for field in ambiguous {
        out.remove(field);
    }
    out
}

pub fn explicit(
    owner: u32,
    fields: &[Pair],
    controls: &HashSet<String>,
) -> Result<Explicit, String> {
    let mut out = vec![];
    for (variable, cell) in fields {
        let root = variable.split('[').next().unwrap();
        if controls.contains(root) {
            if !cell.starts_with("uwDatacontrol") {
                return Err(format!("Unresolved frame control {variable}"));
            }
            out.push((owner, variable.clone(), cell.clone()));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pair(a: &str, b: &str) -> Pair {
        (a.into(), b.into())
    }
    #[test]
    fn only_a_single_source_and_unshadowed_scope_can_supply_a_control() {
        let mut registry = Registry::default();
        for name in ["toggle", "panel", "bad", "local", "other[0]"] {
            registry.record(name.into(), "Control")
        }
        registry.record("panel".into(), "Dialog");
        registry.reject(vec!["bad".into()]);
        let vars = vec![
            pair("int", "handle"),
            pair("int", "used"),
            pair("bool", "flag"),
        ];
        let query = registry
            .query(
                "handle=toggle; DialogControlSetPosition(local);",
                "int local;",
                "used = 0; handleCount=1;",
                &vars,
                &HashSet::new(),
            )
            .unwrap()
            .unwrap();
        assert_eq!(query.variables, BTreeSet::from(["handle".into()]));
        assert_eq!(query.controls, ["toggle"]);
        assert!(query.hidden.contains("local"));
    }

    #[test]
    fn park_releases_only_spent_controls_and_keeps_each_unknown_step() {
        let mut plan = Allocation {
            fields: vec![pair("h", "button"), pair("x", "cost")],
            active: Active::new(),
            counts: vec![],
        };
        let slots = Slots {
            count: 4,
            data: vec![],
            geometry: HashMap::new(),
            controls: HashSet::new(),
            handles: HashSet::from(["h".into()]),
            lines: Lines::from([(1, 1), (3, 3), (4, 3)]),
            models: false,
            borrowed: vec![],
            required: HashMap::from([(4, HashSet::from(["h".into()]))]),
        };
        park(
            &mut plan,
            &slots,
            "Wait(1,0);\nUse(h);\nWait(1,0);\nUse(x);",
            &Lines::new(),
        );
        assert_eq!(plan.active[&1], plan.fields);
        assert_eq!(plan.active[&2], plan.fields);
        assert_eq!(plan.active[&3], [pair("0", "button"), pair("x", "cost")]);
        assert_eq!(plan.active[&4], plan.fields);
        let cell = ("h".into(), "button".into(), "field".into());
        assert_eq!(
            steps(std::slice::from_ref(&cell), &plan.active, 4)["field"],
            [1, 2, 4]
        );
        assert!(steps(&[cell.clone(), cell], &plan.active, 4).is_empty());
    }
    #[test]
    fn missing_steps_or_multiple_writes_cannot_prove_a_scroll_cell() {
        let cells = [("x".into(), "a".into(), "main".into())];
        let mut active = Active::from([(1, vec![pair("x", "a")])]);
        assert!(steps(&cells, &active, 2).is_empty());
        active.insert(2, vec![pair("x", "a"), pair("0", "a")]);
        assert!(steps(&cells, &active, 2).is_empty());
        let keys = HashSet::from(["h".into()]);
        assert!(explicit(1, &[pair("h[0]", "uwDataint1")], &keys).is_err());
    }
}
