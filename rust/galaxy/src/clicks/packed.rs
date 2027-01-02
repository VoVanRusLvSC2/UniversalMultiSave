//! Verify an emitted click report against the assembled archive, including
//! map-local includes. All fields are borrowed from this inspection only.
use super::{
    decimal,
    dispatch::{self, positions, tokens, Words},
    indexed_path, selection,
};
use crate::{packed::delimiters, transfer::registry::subscriptions::signature};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Script<'a> {
    words: Words<'a>,
    phases: HashMap<&'a str, Words<'a>>,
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
            if matches!(name, "UMS_AutoSave" | "UMS_AutoCheckFields")
                && words.get(start) == Some(&"{")
                && script
                    .phases
                    .insert(name, &words[start + 1..ends[start]])
                    .is_some()
            {
                return Err(format!("Duplicate player event phase {name}"));
            }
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
    buttons: HashSet<&'a str>,
    players: HashMap<(&'a str, &'a str), &'a str>,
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
        | "ChildReverseClick57"
        | "ChildChecked49"
        | "ChildSelection69"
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
                ["PlayerBinding", owner, callback, selectors] => {
                    if facts
                        .players
                        .insert((*owner, *callback), *selectors)
                        .is_some()
                    {
                        return Err("Duplicate player binding".into());
                    }
                }
                ["LiveControl48", "Control", path, ..] => {
                    facts.controls.insert(path);
                    if row.get(4) == Some(&"c_triggerControlTypeButton") {
                        facts.buttons.insert(path);
                    }
                }
                ["ChildPresence48", "Control", path, ..] => {
                    facts.children.insert(path);
                }
                ["AttachedButton50", "Control", path, ..] => {
                    facts.attached.insert(path);
                }
                ["RegisteredControl49", "Control", path, ..] => {
                    facts.registered.insert(path);
                    if row.get(4) == Some(&"c_triggerControlTypeButton") {
                        facts.buttons.insert(path);
                    }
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

    fn active_click(&self, route: Route, script: &Script, event: &str) -> Result<(), String> {
        let owner = route.owner;
        let callback = route.function;
        let selectors = crate::transfer::registry::subscriptions::active_binding(event)
            .ok_or("Malformed active click ordinals")?;
        if !matches!(route.category, "RegisteredPointer49" | "ProjectedPointer49")
            || !self.buttons.contains(route.path)
            || self.players.get(&(owner, callback)).copied() != Some(selectors.as_str())
        {
            return Err(format!("Missing startup selector for {owner}"));
        }
        let seats = event["Click@".len()..].split(',').collect::<Vec<_>>();
        let count = seats.len();
        if script.subscriptions.get(owner).map(Vec::len) != Some(count) {
            return Err(format!("Extra or missing player click on {owner}"));
        }
        // The snapshot records the evaluated seat at registration time.
        // Re-evaluating the current group at load would change the binding.
        let mut init = format!(r#"{owner}=TriggerCreate("{callback}");"#);
        for n in seats {
            init.push_str(&format!("UMSX_TriggerAddEventDialogControl({owner},PlayerGroupPlayer(PlayerGroupActive(),{n}),c_invalidDialogControlId,c_triggerControlEventTypeClick);"));
        }
        let init_tokens = tokens(&init)?;
        if positions(script.words, &init_tokens).count() != 1 {
            return Err(format!("Changed player click sequence for {owner}"));
        }
        let key = crate::keys::binding_key(owner, "trigger");
        let permanent =
            include_str!("../../../../src/ums_scenario/galaxy/CheckPermanentTrigger.galaxy");
        let save = include_str!("../../../../src/ums_scenario/galaxy/PlayerEventSave.galaxy");
        let check = include_str!("../../../../src/ums_scenario/galaxy/PlayerEventCheck.galaxy");
        for (phase, guard, capture) in [
            ("UMS_AutoSave", permanent, save),
            ("UMS_AutoCheckFields", "", check),
        ] {
            let body = script
                .phases
                .get(phase)
                .ok_or("Missing player event phase")?;
            let code = format!(r#"k="{key}";{guard} {capture}"#)
                .replace("@field", owner)
                .replace("@callback", callback)
                .replace("@count", &count.to_string())
                .replace("@error", "UMS.Block");
            let needle = tokens(&code)?;
            if positions(body, &needle).count() != 1 {
                return Err(format!("Missing player snapshot guard for {owner}"));
            }
        }
        Ok(())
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
        let mut reverse = matches!(category, "ReverseClick49" | "ChildReverseClick57");
        if category == "ChildReverseClick57" && (target != path || target.contains('[')) {
            return Err("Indirect reversed child click".into());
        }
        let resolved = if route.pointer() {
            let (event, direction) = (extra[0], extra[1]);
            let events = event.split('+').map(str::to_owned).collect::<Vec<_>>();
            let active = event.starts_with("Click@");
            if (!active && signature(&events).as_deref() != Some(event))
                || !matches!(direction, "Forward" | "Reverse")
                || (category != "RegisteredPointer49"
                    && event.contains("Click")
                    && !(category == "ProjectedPointer49" && active))
                || (category == "ChildPointer50" && (target.contains('[') || target != path))
            {
                return Err("Invalid pointer subscription".into());
            }
            if active {
                self.active_click(route, script, event)?;
            } else if subscriptions.len() != events.len()
                || !events.iter().all(|e| matches_event(e))
            {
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
                "RegisteredSelection50" | "ChildSelection69" => "SelectionChanged",
                "CheckedRoute49"
                | "ChildChecked49"
                | "ProjectedChecked49"
                | "RegisteredChecked49" => "Checked",
                _ => "Click",
            };
            if !matches_event(event)
                || matches!(category, "RegisteredClick49" | "ChildSelection69")
                    && subscriptions.len() != 1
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
            "ChildClick49"
            | "ChildReverseClick57"
            | "ChildChecked49"
            | "ChildPointer50"
            | "ChildSelection69" => self.children.contains(path),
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
                        dispatch::worker_local_hits(worker, owner, alias, target, Some(name))
                    };
                }
                if calls.len() > 1 || hits == 0 || hits != count {
                    return Err(format!(
                        "Changed local click dispatch for {target} in {function}"
                    ));
                }
            } else {
                let excluded = category == "ExcludedClick49";
                let mut hits = dispatch::comparisons(body, owner, target, reverse, excluded, None)?;
                if let [name] = calls.as_slice() {
                    hits += dispatch::comparisons(
                        script.workers[name],
                        owner,
                        target,
                        reverse,
                        excluded,
                        name.starts_with("UMSW_Run").then_some(*name),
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
                        | "PlayerBinding"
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

/// Reinspect only the active-player routes against the linked main script
/// and include bodies. Legacy deliveries may split callbacks across files.
pub fn verify_active<'a>(
    main: &[&'a str],
    rows: &[String],
    includes: impl Iterator<Item = &'a str>,
) -> Result<(), String> {
    let active = |s: &str| {
        (s.starts_with("RegisteredPointer49\t") || s.starts_with("ProjectedPointer49\t"))
            && s.contains("\tClick@")
    };
    if !rows.iter().any(|r| active(r)) {
        return Ok(());
    }
    let report: Vec<_> = rows
        .iter()
        .filter(|s| {
            active(s)
                || [
                    "RegisteredControl49\t",
                    "LiveControl48\t",
                    "LoopRepair50\t",
                    "LayerRow50\t",
                    "WidgetPreflight\t",
                    "IndexedWidget48\t",
                    "PlayerBinding\t",
                ]
                .iter()
                .any(|prefix| s.starts_with(*prefix))
        })
        .cloned()
        .collect();
    let mut words = main.to_vec();
    for file in includes {
        words.extend(tokens(file.trim_start_matches('\u{feff}'))?);
    }
    verify(&words, &report)?;
    Ok(())
}

#[cfg(test)]
mod active_tests {
    use super::*;
    #[test]
    fn seat_clicks_require_the_same_startup_and_both_snapshot_guards() {
        let source = r#"
            bool Buy(bool check, bool run) { if(EventDialogControl()==items[i]){return true;} return false; }
            void Init() {
                buy=TriggerCreate("Buy");
                UMSX_TriggerAddEventDialogControl(buy,PlayerGroupPlayer(PlayerGroupActive(),1),c_invalidDialogControlId,c_triggerControlEventTypeClick);
                UMSX_TriggerAddEventDialogControl(buy,PlayerGroupPlayer(PlayerGroupActive(),2),c_invalidDialogControlId,c_triggerControlEventTypeClick);
            }"#;
        let code = r#"void UMS_AutoSave() {
                k="@key";
                if(buy==null || TriggerGetFunction(buy)!="Buy"){
                    DataTableSetString(true,"UMS.Block","Startup trigger changed "+k+" (Buy)");
                    return;
                }
                if(!UMSX_PlayerEventSnapshot(k,buy,"Buy",2,true)){
                    DataTableSetString(true,"UMS.Block","Missing player event Buy");
                    return;
                }
            }
            bool UMS_AutoCheckFields() {
                k="@key";
                if(!UMSX_PlayerEventSnapshot(k,buy,"Buy",2,false)){
                    DataTableSetString(true,"UMS.Block","Registered player changed Buy");
                    return false;
                }
                return true;
            }"#
        .replace("@key", &crate::keys::binding_key("buy", "trigger"));
        let code = code.as_str();
        let rows=vec![
            "RegisteredPointer49\tControl\titems[i0]\tbuy\tBuy\titems[i]\t1\tClick@1,2\tForward".into(),
            "PlayerBinding\tbuy\tBuy\tTriggerAddEventDialogControl,PlayerGroupActive(),1;TriggerAddEventDialogControl,PlayerGroupActive(),2".into(),
            "LoopRepair50\tControl\titems[i0]\tmenu\t0\t10".into(),
            "RegisteredControl49\tControl\titems[i0]\tmenu\tc_triggerControlTypeButton\tpointer:1:constructor".into(),
        ];
        let check = |body: &str, main: &str, entries: &[String]| {
            verify_active(&tokens(main).unwrap(), entries, std::iter::once(body))
        };
        check(source, code, &rows).unwrap();
        let projected = vec![
            rows[0].replace("RegisteredPointer49", "ProjectedPointer49"),
            rows[1].clone(),
            "LiveControl48\tControl\titems[i0]\tmenu\tc_triggerControlTypeButton".into(),
        ];
        check(source, code, &projected).unwrap();
        let mut wrong = projected.clone();
        wrong[2] = wrong[2].replace("Button", "Image");
        assert!(check(source, code, &wrong).is_err());
        assert!(check(source, &code.replace("2,false", "1,false"), &projected).is_err());
        for bad in [
            source.replace("Active(),2", "Active(),1"),
            source.replace("c_invalidDialogControlId", "items[1]"),
            source.replace("UMSX_TriggerAddEvent", "TriggerAddEvent"),
            source.replace("EventTypeClick", "EventTypeChecked"),
            source.replace("items[i]", "items[j]"),
        ] {
            assert!(check(&bad, code, &rows).is_err());
            assert!(check(&bad, code, &projected).is_err());
        }
        assert!(check(source, &code.replace("2,false", "1,false"), &rows).is_err());
        assert!(check(source, &code.replace("UMS_AutoSave", "Unused"), &rows).is_err());
        assert!(check(
            source,
            &code.replace("return false;", "return true;"),
            &rows
        )
        .is_err());
        let mut omitted = rows.clone();
        omitted.remove(1);
        assert!(check(source, code, &omitted).is_err());
    }
}
