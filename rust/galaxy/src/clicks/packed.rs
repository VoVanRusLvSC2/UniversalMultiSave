//! Verify an emitted click report against the assembled archive, including
//! map-local includes. All fields are borrowed from this inspection only.
use super::{
    decimal,
    dispatch::{self, positions, tokens, Words},
    indexed_path, selection,
};
use crate::{delimiters::Delimiters, transfer::registry::subscriptions::signature};
use std::collections::{HashMap, HashSet};

pub(super) fn delimiters(words: Words) -> Result<Vec<usize>, String> {
    let mut pairs = vec![0; words.len()];
    let mut stack = Delimiters::default();
    for (i, t) in words.iter().enumerate() {
        if let Some(open) = stack.push(t, 1, i).map_err(|e| e.to_string())? {
            pairs[open] = i;
        }
    }
    stack.finish().map_err(|e| e.to_string())?;
    Ok(pairs)
}

#[derive(Default)]
pub(super) struct Script<'a> {
    words: Words<'a>,
    signatures: HashMap<&'a str, Words<'a>>,
    bodies: HashMap<&'a str, Words<'a>>,
    pub workers: HashMap<&'a str, Words<'a>>,
    subscriptions: HashMap<&'a str, Vec<Words<'a>>>,
    creators: HashMap<(&'a str, &'a str), usize>,
}
impl<'a> Script<'a> {
    pub fn body(&self, name: &str) -> Result<Words<'a>, String> {
        self.bodies
            .get(name)
            .copied()
            .ok_or_else(|| format!("Missing click callback {name}"))
    }
    fn parse(words: Words<'a>, callbacks: &HashSet<String>) -> Result<Self, String> {
        let ends = delimiters(words)?;
        let mut script = Self {
            words,
            ..Self::default()
        };
        for (i, pair) in words.windows(2).enumerate() {
            let name = pair[0];
            if pair[1] != "(" {
                continue;
            }
            let start = ends[i + 1] + 1;
            let args = &words[i + 2..start - 1];
            if i > 0 && words[i - 1] == "bool" && words.get(start) == Some(&"{") {
                let body = &words[start + 1..ends[start]];
                if dispatch::worker(name) && script.workers.insert(name, body).is_some() {
                    return Err(format!("Duplicate click worker {name}"));
                }
                if callbacks.contains(name) {
                    if script.bodies.insert(name, body).is_some() {
                        return Err(format!("Duplicate click callback {name}"));
                    }
                    script.signatures.insert(name, args);
                }
            }
            if matches!(
                name,
                "TriggerAddEventDialogControl" | "UMSX_TriggerAddEventDialogControl"
            ) {
                if let Some(&owner) = args.first() {
                    script.subscriptions.entry(owner).or_default().push(args);
                }
            }
            if name == "TriggerCreate" && i >= 2 && words[i - 1] == "=" && args.len() == 1 {
                *script.creators.entry((words[i - 2], args[0])).or_default() += 1;
            }
        }
        Ok(script)
    }

    fn dispatched(&self, w: Words<'a>) -> Vec<&'a str> {
        w.windows(4)
            .filter_map(|row| {
                (row[1..] == ["(", ")", ";"] && self.workers.contains_key(row[0])).then_some(row[0])
            })
            .collect()
    }
    fn predicate(&self, f: &str, caller: &str, arg: &str) -> Result<(), String> {
        let parent = self.body(caller)?;
        let dispatch: Vec<_> = self
            .dispatched(parent)
            .into_iter()
            .filter(|n| n.starts_with("UMSX_Action"))
            .collect();
        let expression = format!("{f}({arg})");
        let call = tokens(&expression)?;
        let hits = positions(parent, &call).count()
            + dispatch
                .iter()
                .map(|n| positions(self.workers[n], &call).count())
                .sum::<usize>();
        let uses = self
            .words
            .iter()
            .enumerate()
            .filter(|&(i, w)| *w == f && (i == 0 || self.words[i - 1] != "bool"))
            .count();
        if hits != 1
            || dispatch.len() > 1
            || uses != 1
            || self.words.contains(&format!("\"{f}\"").as_str())
        {
            return Err(format!("Unverified click predicate {f}"));
        }
        Ok(())
    }
    fn unwrapped(&self, f: &str, registered: bool) -> Result<Words<'a>, String> {
        let body = self.body(f)?;
        let inner = format!("umsScriptBody_{f}");
        if !registered || !self.bodies.contains_key(inner.as_str()) {
            return Ok(body);
        }
        let sig = self.signatures[f];
        if !matches!(sig, ["bool", _, ",", "bool", _])
            || self.signatures[inner.as_str()] != sig
            || body
                != [
                    "if",
                    "(",
                    "UMSX_Held",
                    "(",
                    ")",
                    ")",
                    "{",
                    "return",
                    "false",
                    ";",
                    "}",
                    "return",
                    &inner,
                    "(",
                    sig[1],
                    ",",
                    sig[4],
                    ")",
                    ";",
                ]
        {
            return Err(format!("Changed registered click wrapper for {f}"));
        }
        self.body(&inner)
    }
}

#[derive(Copy, Clone)]
pub(super) struct Route<'a> {
    category: &'a str,
    pub path: &'a str,
    pub owner: &'a str,
    pub function: &'a str,
    pub target: &'a str,
    count: usize,
    extra: Words<'a>,
}
impl Route<'_> {
    fn registered(&self) -> bool {
        matches!(
            self.category,
            "RegisteredClick49"
                | "RegisteredChecked49"
                | "RegisteredPointer49"
                | "RegisteredSelection50"
        )
    }
    fn pointer(&self) -> bool {
        matches!(
            self.category,
            "RegisteredPointer49" | "ProjectedPointer49" | "ChildPointer50"
        )
    }
}
#[derive(Default)]
struct Inventory<'a> {
    controls: HashSet<&'a str>,
    children: HashSet<&'a str>,
    attached: HashSet<&'a str>,
    registered: HashSet<&'a str>,
    selectors: HashSet<&'a str>,
    loops: HashSet<&'a str>,
    callbacks: HashSet<String>,
    routes: Vec<Route<'a>>,
    selections: Vec<Words<'a>>,
}

fn route_arity(tag: &str) -> Option<usize> {
    match tag {
        "RegisteredPointer49" | "ProjectedPointer49" | "ChildPointer50" | "PredicateClick49" => {
            Some(9)
        }
        "LocalClick49" => Some(8),
        "ClickRoute48"
        | "CheckedRoute49"
        | "RegisteredClick49"
        | "RegisteredChecked49"
        | "RegisteredSelection50"
        | "IndexedClick49"
        | "ReverseClick49"
        | "ExcludedClick49"
        | "ChildClick49"
        | "ChildChecked49"
        | "ProjectedChecked49"
        | "SelectorClick49" => Some(7),
        _ => None,
    }
}

pub fn relevant(rows: &[String]) -> bool {
    rows.iter()
        .filter_map(|s| s.split_once('\t'))
        .any(|(tag, _)| tag == "ClickSelection48" || route_arity(tag).is_some())
}

impl<'a> Inventory<'a> {
    fn read(rows: &'a [Vec<&'a str>]) -> Result<Self, String> {
        let mut facts = Self::default();
        let mut parents = HashMap::new();
        let mut indexed = vec![];
        let mut seen = HashSet::new();
        for row in rows {
            match row.as_slice() {
                ["LiveControl48", "Control", path, ..] => {
                    facts.controls.insert(path);
                }
                ["ChildPresence48", "Control", path, ..] => {
                    facts.children.insert(path);
                }
                ["AttachedButton50", "Control", path, ..] => {
                    facts.attached.insert(path);
                }
                ["RegisteredControl49", "Control", path, ..] => {
                    facts.registered.insert(path);
                }
                ["SelectorArray49", _, path, ..] => {
                    facts.selectors.insert(path);
                }
                ["LoopRepair50" | "LayerRow50", "Control", path, ..] => {
                    facts.loops.insert(path);
                }
                ["WidgetPreflight", _, path, parent, ..] => {
                    parents.insert(*path, *parent);
                }
                ["IndexedWidget48", child, parent, "libNtve_gf_CreateDialogItemButton", ..] => {
                    indexed.push((*child, *parent))
                }
                ["ClickSelection48", ..] => facts.selections.push(row),
                [tag, ..] if route_arity(tag).is_some() => {
                    if route_arity(tag) != Some(row.len())
                        || row[1] != "Control"
                        || !seen.insert(&row[..7])
                    {
                        return Err(format!("Invalid or duplicate click route {tag}"));
                    }
                    let route = Route {
                        category: tag,
                        path: row[2],
                        owner: row[3],
                        function: row[4],
                        target: row[5],
                        count: row[6].parse().map_err(|_| "Invalid click count")?,
                        extra: &row[7..],
                    };
                    facts.callbacks.insert(route.function.into());
                    if route.registered() {
                        facts
                            .callbacks
                            .insert(format!("umsScriptBody_{}", route.function));
                    }
                    if *tag == "PredicateClick49" {
                        facts.callbacks.insert(row[7].into());
                    }
                    facts.routes.push(route);
                }
                _ => {}
            }
        }
        for (child, parent) in indexed {
            if child.ends_with("[i0]")
                && parent.ends_with("[i0]")
                && parents.get(child) == Some(&parent)
                && parents.get(parent) == Some(&"-")
            {
                facts.loops.insert(child);
            }
        }
        Ok(facts)
    }

    fn registration(&self, route: Route, script: &Script) -> Result<bool, String> {
        let Route {
            category,
            path,
            owner,
            function,
            target,
            extra,
            ..
        } = route;
        let subscriptions = script
            .subscriptions
            .get(owner)
            .map_or(&[][..], Vec::as_slice);
        let matches_event = |name: &str| {
            let symbol = format!("c_triggerControlEventType{name}");
            let args = [
                owner,
                ",",
                "c_playerAny",
                ",",
                "c_invalidDialogControlId",
                ",",
                symbol.as_str(),
            ];
            subscriptions.iter().filter(|row| **row == args).count() == 1
        };
        let mut reverse = category == "ReverseClick49";
        let resolved = if route.pointer() {
            let (event, direction) = (extra[0], extra[1]);
            let events = event.split('+').map(str::to_owned).collect::<Vec<_>>();
            if signature(&events).as_deref() != Some(event)
                || !matches!(direction, "Forward" | "Reverse")
                || (category != "RegisteredPointer49" && event.contains("Click"))
                || (category == "ChildPointer50"
                    && (target.contains('[') || direction != "Forward"))
            {
                return Err("Invalid pointer subscription".into());
            }
            if subscriptions.len() != events.len() || !events.iter().all(|e| matches_event(e)) {
                return Err(format!(
                    "Incomplete or duplicated pointer subscriptions for {target}"
                ));
            }
            reverse = direction == "Reverse";
            if category == "ProjectedPointer49" || self.loops.contains(path) {
                indexed_path(target)
            } else {
                target.to_string()
            }
        } else {
            let event = match category {
                "RegisteredSelection50" => "SelectionChanged",
                "CheckedRoute49"
                | "ChildChecked49"
                | "ProjectedChecked49"
                | "RegisteredChecked49" => "Checked",
                _ => "Click",
            };
            if !matches_event(event) || category == "RegisteredClick49" && subscriptions.len() != 1
            {
                return Err(format!("Invalid click registration for {target}"));
            }
            match category {
                "SelectorClick49" | "LocalClick49" | "IndexedClick49" | "ReverseClick49"
                | "ExcludedClick49" | "ProjectedChecked49" | "PredicateClick49" => {
                    indexed_path(target)
                }
                "RegisteredChecked49" if indexed_path(target) == indexed_path(path) => {
                    path.to_string()
                }
                _ => target
                    .strip_suffix(']')
                    .and_then(|v| v.rsplit_once('['))
                    .filter(|(_, slot)| decimal(slot))
                    .map_or_else(|| target.to_string(), |(base, _)| format!("{base}[i0]")),
            }
        };
        let allowed = match category {
            "ChildClick49" | "ChildChecked49" | "ChildPointer50" => self.children.contains(path),
            "SelectorClick49" => self.selectors.contains(path),
            "LocalClick49" => {
                self.attached.contains(path)
                    || self.children.contains(path)
                    || self.controls.contains(path)
            }
            _ if route.registered() => self.registered.contains(path),
            _ => self.controls.contains(path),
        };
        let callback = if category == "PredicateClick49" {
            script.predicate(function, extra[0], extra[1])?;
            extra[0]
        } else {
            function
        };
        let name = format!("\"{callback}\"");
        if !allowed || resolved != path || script.creators.get(&(owner, name.as_str())) != Some(&1)
        {
            return Err(format!("Invalid click registration for {target}"));
        }
        Ok(reverse)
    }

    fn verify(&self, script: &Script) -> Result<usize, String> {
        for &route in &self.routes {
            let reverse = self.registration(route, script)?;
            let Route {
                category,
                owner,
                function,
                target,
                count,
                ..
            } = route;
            let body = script.unwrapped(function, route.registered())?;
            let calls = script.dispatched(body);
            if category == "LocalClick49" {
                let alias = route.extra[0];
                let mut hits = dispatch::local_hits(body, alias, target);
                for name in &calls {
                    let worker = script.workers[name];
                    hits += if name.starts_with("UMSX_Action") {
                        dispatch::local_hits(worker, alias, target)
                    } else {
                        dispatch::resumed_local_hits(worker, owner, alias, target)
                    };
                }
                if calls.len() > 1 || hits == 0 || hits != count {
                    return Err(format!(
                        "Changed local click dispatch for {target} in {function}"
                    ));
                }
            } else {
                let excluded = category == "ExcludedClick49";
                let mut hits =
                    dispatch::comparisons(body, owner, target, reverse, excluded, false)?;
                if let [name] = calls.as_slice() {
                    hits += dispatch::comparisons(
                        script.workers[name],
                        owner,
                        target,
                        reverse,
                        excluded,
                        name.starts_with("UMSW_Run"),
                    )?;
                }
                if hits == 0 || hits != count {
                    return Err(format!(
                        "Missing or changed click comparison for {target} in {function}"
                    ));
                }
            }
        }
        for row in &self.selections {
            selection::verify(row, &self.routes, script)?;
        }
        Ok(self.routes.len())
    }
}

pub fn verify(words: Words, rows: &[String]) -> Result<usize, String> {
    if !relevant(rows) {
        return Ok(0);
    }
    let columns: Vec<Vec<_>> = rows
        .iter()
        .filter_map(|row| {
            let (tag, _) = row.split_once('\t')?;
            (route_arity(tag).is_some()
                || matches!(
                    tag,
                    "ClickSelection48"
                        | "LiveControl48"
                        | "ChildPresence48"
                        | "AttachedButton50"
                        | "RegisteredControl49"
                        | "SelectorArray49"
                        | "LoopRepair50"
                        | "LayerRow50"
                        | "WidgetPreflight"
                        | "IndexedWidget48"
                ))
            .then(|| row.split('\t').collect())
        })
        .collect();
    let inventory = Inventory::read(&columns)?;
    if inventory.routes.is_empty() {
        return Err("Missing click selection comparisons".into());
    }
    inventory.verify(&Script::parse(words, &inventory.callbacks)?)
}
