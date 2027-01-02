//! Validate stock control properties from the resolved owner inventory.
//! Runtime calls are consumed by (phase, bank key, operation). A sample
//! under another control, or even a second correct sample, is an error.
use super::{
    calls::{endpoints, lex},
    key, CHECK, PREP, SAVE,
};
use crate::{
    keys::binding_key,
    transfer::{
        owners::grid_key,
        profiles::{self, Meter},
        projection, Names, Routes,
    },
};
use std::collections::{HashMap, HashSet};
type Check<T> = Result<T, String>;
pub type Raw = HashMap<String, (String, String, String)>;

fn records<'a>(rows: &'a [String], tag: &'static str) -> impl Iterator<Item = Vec<&'a str>> {
    rows.iter().filter_map(move |r| {
        r.strip_prefix(tag)?
            .strip_prefix('\t')
            .map(|s| s.split('\t').collect())
    })
}
fn columns<'a, const N: usize>(row: &[&'a str], tag: &str) -> Check<[&'a str; N]> {
    row.try_into().map_err(|_| format!("Invalid {tag} row"))
}
fn is_control(raw: &Raw, code: &str, child: &str, parent: &str, native: &str) -> bool {
    raw.get(code)
        .is_some_and(|(path, host, kind)| path == child && host == parent && kind == native)
}
fn csv(list: &str) -> Names {
    list.split(',').map(str::to_owned).collect()
}

fn forms(words: &[&str], ends: &[usize], rows: &[String], raw: &Raw, split: &Routes) -> Check<()> {
    let mut expected = HashMap::new();
    for row in records(rows, "StockForm49") {
        let [role, owner, total, names] = columns(&row, "StockForm49")?;
        let name = format!("UMSX_UI{}", binding_key(owner, "Dialog"));
        let n = total
            .parse::<usize>()
            .map_err(|_| format!("Bad stock form {owner}"))?;
        if role != "Dialog" || expected.insert(name, (owner, n, names)).is_some() {
            return Err(format!("Bad stock form {owner}"));
        }
    }
    if expected.is_empty() {
        return Ok(());
    }
    let mut seen = HashSet::new();
    for (i, w) in words.windows(5).enumerate() {
        if w[0] != "void" || w[2..] != ["(", ")", "{"] {
            continue;
        }
        let Some(&(owner, total, fields)) = expected.get(w[1]) else {
            continue;
        };
        let mut children = Vec::new();
        let mut calls = 0;
        for j in i + 5..ends[i + 4] {
            let op = words[j];
            if words[j + 1] != "(" || !op.starts_with(|c: char| c == '_' || c.is_alphabetic()) {
                continue;
            }
            if matches!(
                op,
                "if" | "DialogCreate"
                    | "DialogLastCreated"
                    | "StringExternal"
                    | "StringToText"
                    | "Color"
                    | "ColorWithAlpha"
                    | "DataTableSetString"
            ) {
                continue;
            }
            let Some(kind @ ("Label" | "Button" | "CheckBox")) =
                op.strip_prefix("UMSX_libNtve_gf_CreateDialogItem")
            else {
                return Err(format!("Unexpected call {op} in stock form {owner}"));
            };
            calls += 1;
            if words.get(j + 1..j + 4) != Some(&["(", owner, ","]) {
                return Err(format!("Wrong form owner {owner}"));
            }
            if words[j - 1] != "=" {
                if kind != "Label" {
                    return Err(format!("Unclaimed interactive control in {owner}"));
                }
                continue;
            }
            let child = words[j - 2];
            if words[j - 3] == "."
                || !is_control(
                    raw,
                    &key(child, "Control"),
                    child,
                    owner,
                    &format!("c_triggerControlType{kind}"),
                )
                || split.get(child).map(String::as_str) != Some(owner)
            {
                return Err(format!("Wrong stock control {child}"));
            }
            children.push(child)
        }
        if calls != total || !children.into_iter().eq(fields.split(',')) || !seen.insert(w[1]) {
            return Err(format!("Changed stock form order for {owner}"));
        }
    }
    if seen.len() != expected.len() {
        return Err("Missing stock form factory".into());
    }
    Ok(())
}

const SAMPLE: &str = "UMSF49_SampleRecord";
const LIVE: &str = "UMSF49_SampleLive";
const ACTIVE: &str = "UMSF66_ActiveImage";
const HISTORY: &str = "UMSF49_GraphHistory";
const PANEL: &str = "UMSF49_PanelAnchor";
const NAMED: &str = "UMSF49_NamedAnchor";
const FIXED: &str = "UMSF50_FixedMeter";
const METER: &str = "UMSF50_Meter";
const DECOR: &str = "UMSF49_Decoration";
const TIMED: &str = "UMSF96_Caption";
const GRAPH: &str = "UMSF49_GraphControl";

#[derive(Default, Clone)]
struct Plan {
    calls: HashMap<(&'static str, String, &'static str), String>,
    registered: Names,
    require_graph: bool,
    require_sample: bool,
    require_clock: bool,
}
impl Plan {
    fn add(&mut self, phase: &'static str, k: &str, op: &'static str, args: String) -> Check<()> {
        if self.calls.insert((phase, k.to_owned(), op), args).is_some() {
            return Err(format!("Duplicate {op} guard for {k} in {phase}"));
        }
        Ok(())
    }
    fn anchors(&mut self, rows: &[String], raw: &Raw, edges: &HashMap<&str, &str>) -> Check<Names> {
        let mut anchors = HashSet::new();
        let mut layout = Names::new();
        let mut bindings = HashMap::new();
        for r in records(rows, "LayoutBinding") {
            if let ["c_triggerControlTypePanel", panel, name, ..] = r.as_slice() {
                bindings.insert(*panel, name.trim());
            }
        }
        for r in records(rows, "PanelAnchor49") {
            let [role, child, panel, location] = columns(&r, "PanelAnchor49")?;
            if role != "Control"
                || !edges.contains_key(child)
                || bindings.get(panel) != Some(&location)
                || child.contains('[')
                || panel.contains('[')
                || !anchors.insert((child, panel))
                || child == panel
            {
                return Err(format!("Unproven stock panel for {child}"));
            }
            let k = key(child, role);
            let target = key(panel, role);
            self.add(CHECK, &k, PANEL, format!("k,{target},0,{location},true"))?;
            self.add(
                PREP,
                &k,
                PANEL,
                format!("k,{target},{panel},{location},false"),
            )?;
            layout.insert(child.to_owned());
        }
        for r in records(rows, "NamedAnchor49") {
            let [role, child, anchor, limit] = columns(&r, "NamedAnchor49")?;
            if limit.parse::<usize>().unwrap_or_default() == 0 {
                return Err("Invalid anchor capacity".into());
            }
            let k = key(child, role);
            if role != "Control"
                || child == anchor
                || !edges.contains_key(child)
                || !edges.contains_key(anchor)
                || !raw.contains_key(&key(anchor, role))
                || !raw.contains_key(&k)
                || !child.contains('[')
                || child.matches('[').count() != anchor.matches('[').count()
                || !anchors.insert((child, anchor))
            {
                return Err(format!("Unproven named anchor for {child}"));
            }
            let target = grid_key(anchor)?;
            self.add(CHECK, &k, NAMED, format!("k,{target},0,true,i0<{limit}"))?;
            self.add(
                PREP,
                &k,
                NAMED,
                format!("k,{target},{child},false,i0<{limit}"),
            )?;
            layout.insert(child.to_owned());
            self.require_graph = true;
        }
        for r in records(rows, "GraphAnchor49") {
            let [role, child, anchor] = columns(&r, "GraphAnchor49")?;
            if role != "Control"
                || !anchors.insert((child, anchor))
                || child == anchor
                || !edges.contains_key(child)
                || edges.get(anchor) != edges.get(child)
            {
                return Err(format!("Unproven layout anchor for {child}"));
            }
            layout.insert(child.to_owned());
        }
        Ok(layout)
    }

    fn controls(
        &mut self,
        rows: &[String],
        raw: &Raw,
        split: &Routes,
        history: &Names,
    ) -> Check<Names> {
        let mut edges = HashMap::new();
        for row in records(rows, "WindowEdge49") {
            let [_, child, _, parent, ..] = row.as_slice() else {
                return Err("Incomplete window edge".into());
            };
            edges.insert(*child, *parent);
        }
        let layout = self.anchors(rows, raw, &edges)?;
        let mut required = Names::new();
        let routes = projection::routes(rows, true);
        let checked: HashSet<_> = records(rows, "ProjectedChecked49")
            .filter_map(|row| match row.as_slice() {
                ["Control", field, _, handler, _, _] => Some((*field, *handler)),
                _ => None,
            })
            .collect();
        let cursor: HashSet<_> = records(rows, "CursorGuard49")
            .filter_map(|r| r.get(1).copied())
            .collect();
        let mut available = HashSet::new();
        let mut animated = HashSet::new();
        let mut timed = HashSet::new();
        for row in rows {
            let mut fields = row.splitn(4, '\t');
            let (Some(status), Some("Control"), Some(child), Some(desc)) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let stock = desc.starts_with("Stock decoration with separate window");
            let checkbox = desc.starts_with("Stock checkbox with ordered");
            if status == "Supported"
                && (stock
                    || checkbox
                    || desc.starts_with("Projected stock control")
                    || desc.starts_with("Conditional stock list."))
                || status == "Partial" && (stock || checkbox) && cursor.contains(child)
            {
                available.insert(child);
            }
            if status == "Partial" && stock && desc.contains("Character position unavailable") {
                animated.insert(child);
                available.insert(child);
            }
            if stock && desc.contains("Caption deadline checked") {
                timed.insert(child);
                animated.insert(child);
            }
        }
        let mut fixed = HashMap::new();
        for row in records(rows, "FixedMeter50") {
            let [role, child, slot, baseline] = columns(&row, "FixedMeter50")?;
            if role != "Control"
                || child.matches('[').count() != 1
                || !child.contains("[i0]")
                || slot.parse::<usize>().is_err()
                || fixed.insert(child, (slot, csv(baseline))).is_some()
            {
                return Err(format!("Invalid fixed meter {child}"));
            }
        }
        let mut projected = Names::new();
        let mut guards = Names::new();
        // Ordered lists have branch receipts instead of a single unconditional
        // constructor. Require their normal property checks in BOTH phases.
        for row in records(rows, "ChoiceLayers51") {
            let [role, child, parent] = columns(&row, "ChoiceLayers51")?;
            let k = key(child, role);
            if role != "Control"
                || !available.remove(child)
                || !guards.insert(k.clone())
                || !is_control(raw, &k, child, parent, "c_triggerControlTypePulldown")
            {
                return Err(format!("Unproven conditional stock list {child}"));
            }
            projected.insert(k);
            self.require_graph = true;
        }
        for row in records(rows, "GraphControl49") {
            let [role, child, parent, kind, maker, writes, events] =
                columns(&row, "GraphControl49")?;
            let k = key(child, role);
            let makers = [maker.to_owned()];
            let ops = csv(writes);
            let reads = profiles::projected_reads(kind, maker, &ops);
            if ops.iter().any(|op| {
                (op.starts_with("DialogControlGet") || op == "DialogControlIsEnabled")
                    && !reads.contains(op)
            }) {
                return Err(format!("Unverified projected read for {child}"));
            }
            let checkbox = kind == "CheckBox" && maker == "libNtve_gf_CreateDialogItemCheckBox";
            let edit = kind == "EditBox"
                && maker == "DialogControlCreate"
                && profiles::literal_edit_owner(child, parent)
                && events == "-"
                && profiles::direct_edit_contract(&ops);
            let progress = kind == "ProgressBar" && events == "-";
            let meter = if let Some((slot, baseline)) = fixed.remove(child) {
                if !progress || !Meter::Fixed.accepts(&makers, &ops, false, false, &baseline) {
                    return Err(format!("Incomplete meter effects {child}"));
                }
                for phase in [CHECK, PREP] {
                    self.add(
                        phase,
                        &k,
                        FIXED,
                        format!("k,{child},i0,{slot},{}", phase == CHECK),
                    )?;
                }
                true
            } else {
                progress && Meter::Seat.accepts(&makers, &ops, false, false, &Names::new())
            };
            if role != "Control"
                || !checkbox && !meter && !edit && !matches!(kind, "Image" | "Label" | "Button")
                || !available.remove(child)
                || edges.get(child) != Some(&parent)
                || !guards.insert(k.clone())
                || maker.is_empty()
                || writes.is_empty()
                || !is_control(
                    raw,
                    &k,
                    child,
                    parent,
                    &format!("c_triggerControlType{kind}"),
                )
                || events.split(',').any(|event| {
                    event != "-"
                        && (!routes.contains(&(child.to_owned(), event.to_owned()))
                            || checkbox && !checked.contains(&(child, event)))
                })
            {
                return Err(format!("Unproven projected control {child}"));
            }
            if ops.contains("DialogControlSetPositionRelative") {
                required.insert(child.to_owned());
            }
            projected.insert(k);
            self.require_graph |= meter;
        }
        for row in records(rows, "CheckedRoute49") {
            let child = *row.get(1).ok_or("Malformed checkbox route")?;
            let k = key(child, "Control");
            if guards.insert(k.clone())
                && (!available.remove(child)
                    || !split.contains_key(child)
                    || !raw
                        .get(&k)
                        .is_some_and(|v| v.2 == "c_triggerControlTypeCheckBox"))
            {
                return Err(format!("Unproven checkbox {child}"));
            }
        }
        for row in records(rows, "Decoration49") {
            let [role, child, parent, kind, effects] = columns(&row, "Decoration49")?;
            let k = key(child, role);
            if animated.contains(child) != effects.split(',').any(|e| e == "AnimatedWriteout")
                || timed.contains(child) != (profile(kind, effects) == "TimedLabel")
            {
                return Err(format!("Incorrect writeout evidence {child}"));
            }
            if role != "Control"
                || !matches!(kind, "Image" | "Label")
                || !available.remove(child)
                || !guards.insert(k.clone())
                || !is_control(
                    raw,
                    &k,
                    child,
                    parent,
                    &format!("c_triggerControlType{kind}"),
                )
                || split.get(child).map(String::as_str) != Some(parent)
            {
                return Err(format!("Unproven decoration {child}"));
            }
        }
        if layout != required {
            return Err("Missing or unexpected projected layout edge".into());
        }
        if !available.is_empty() || !fixed.is_empty() {
            return Err("Missing decoration evidence".into());
        }
        for k in guards {
            let (child, parent, native) = &raw[&k];
            let op = if native == "c_triggerControlTypeProgressBar" {
                METER
            } else if projected.contains(&k) {
                GRAPH
            } else if timed.contains(child.as_str()) {
                self.require_clock = true;
                TIMED
            } else {
                DECOR
            };
            self.add(CHECK, &k, op, format!("k,0,0,{native},true"))?;
            self.add(PREP, &k, op, format!("k,{child},{parent},{native},false"))?;
            if projected.contains(&k) && history.contains(&k) {
                for phase in [CHECK, PREP] {
                    self.add(
                        phase,
                        &k,
                        HISTORY,
                        format!("k,{parent},{native},{}", phase == CHECK),
                    )?;
                }
            }
        }
        Ok(projected)
    }

    fn samples(
        &mut self,
        rows: &[String],
        raw: &Raw,
        projected: &Names,
        history: &Names,
    ) -> Check<()> {
        let mut builders = HashMap::new();
        let mut direct = HashMap::new();
        for row in records(rows, "BuilderControl49") {
            let [_, field, parent, native, codec, writes] = columns(&row, "BuilderControl49")?;
            if codec == "Raw48" {
                builders.insert(field, (parent, native));
            } else if codec == "Child"
                && native == "c_triggerControlTypeImage"
                && !field.contains('[')
                && csv(writes).contains("libNtve_gf_SetDialogItemDesaturationColor")
                && rows.contains(&format!("ChildPresence48\tControl\t{field}\t{parent}"))
            {
                direct.insert(field, native);
            }
        }
        let mut registered = HashMap::new();
        for row in records(rows, "RegisteredControl49") {
            let [_, child, _, native, writes, ..] = row.as_slice() else {
                return Err("Invalid registered control".into());
            };
            registered.insert(*child, (*native, csv(writes)));
        }
        for tag in ["StockSample49", "RegisteredSample50"] {
            for row in records(rows, tag) {
                let [role, child, kind, flags] = columns(&row, tag)?;
                let k = key(child, role);
                let native = format!("c_triggerControlType{kind}");
                let bits = flags.parse::<u32>().unwrap_or_default();
                if tag == "StockSample49" && direct.contains_key(child) {
                    if role != "Control"
                        || direct[child] != native
                        || flags != "32768"
                        || raw.contains_key(&k)
                        || history.contains(&k)
                    {
                        return Err(format!("Invalid direct stock sample {child}"));
                    }
                    self.add(SAVE, &k, ACTIVE, format!("k,{child},0"))?;
                    self.add(CHECK, &k, ACTIVE, "k,0,1".into())?;
                    self.add(PREP, &k, ACTIVE, format!("k,{child},2"))?;
                    self.require_sample = true;
                    continue;
                }
                let proven = if tag == "RegisteredSample50" {
                    self.registered.insert(k.clone());
                    let maker = format!("libNtve_gf_CreateDialogItem{kind}");
                    registered.get(child).is_some_and(|(target, writes)| {
                        let mask = profiles::samples(kind, &[maker], writes, None);
                        *target == native
                            && !child.contains('[')
                            && matches!(kind, "Label" | "Image")
                            && bits & mask == bits
                    })
                } else {
                    projected.contains(&k) && raw[&k].2 == native
                        || builders.get(child).is_some_and(|(host, ty)| {
                            *ty == native && is_control(raw, &k, child, host, &native)
                        })
                };
                if role != "Control"
                    || !proven
                    || history.contains(&k)
                    || bits == 0
                    || !flags.bytes().all(|v| v.is_ascii_digit())
                {
                    return Err(format!("Unknown stock sample {child}"));
                }
                self.add(SAVE, &k, LIVE, format!("k,{child},{native},{flags}"))?;
                self.add(CHECK, &k, SAMPLE, format!("k,0,{native},{flags},true"))?;
                self.add(
                    PREP,
                    &k,
                    SAMPLE,
                    format!("k,{child},{native},{flags},false"),
                )?;
                self.require_sample = true;
            }
        }
        Ok(())
    }

    fn verify(mut self, words: &[&str], ends: &[usize]) -> Check<()> {
        for (needed, src, label) in [
            (self.require_clock, galaxy!("Decoration49"), "caption clock"),
            (
                self.require_sample,
                galaxy!("StockSample49"),
                "stock sampling",
            ),
            (
                self.require_graph,
                galaxy!("GraphControl49"),
                "projected control",
            ),
        ] {
            if needed {
                let template = lex(src)?;
                if words
                    .windows(template.len())
                    .filter(|w| *w == template)
                    .count()
                    != 1
                {
                    return Err(format!("Changed {label} runtime"));
                }
            }
        }
        let registered_live = lex(r#"UMS_SaveInt(k+"Slot47",2);if(!"#)?;
        let registered_check =
            lex(r#"if(UMS_LoadInt(k+"Slot47")==2&&(UMS_LoadInt(k+"Raw48")==1||!"#)?;
        for (i, pair) in words.windows(2).enumerate() {
            let phase = match pair[0] {
                SAVE => SAVE,
                CHECK => CHECK,
                PREP => PREP,
                _ => continue,
            };
            if pair[1] != "(" {
                continue;
            }
            let start = ends[i + 1] + 1;
            if words.get(start) != Some(&"{") {
                continue;
            }
            let mut k = "";
            let mut layout = false;
            for j in start + 1..ends[start] {
                let word = words[j];
                if words[..j].ends_with(&["k", "="]) {
                    k = if word.starts_with("\"A") { word } else { "" };
                }
                if words[j..].starts_with(&["UMSX_EndLayout", "(", ")", ";"]) {
                    layout = true;
                }
                let Some(op) = [
                    METER, FIXED, DECOR, TIMED, GRAPH, PANEL, NAMED, HISTORY, LIVE, SAMPLE, ACTIVE,
                ]
                .into_iter()
                .find(|op| *op == word) else {
                    continue;
                };
                if matches!(op, PANEL | NAMED) && phase == PREP && !layout {
                    return Err(format!("Premature {op} for {k}"));
                }
                let Some(args) = self.calls.remove(&(phase, k.to_owned(), op)) else {
                    return Err(format!("Unexpected {op} for {k} in {phase}"));
                };
                let nested = phase == CHECK && op == SAMPLE && self.registered.contains(k);
                let failure: &[&str] = if nested {
                    &[")", ")", "{", "return", "false", ";", "}"]
                } else if phase == SAVE {
                    &[")", "{", "return", ";", "}"]
                } else {
                    &[")", "{", "return", "false", ";", "}"]
                };
                if !nested && !words[..j].ends_with(&["if", "(", "!"])
                    || !words[ends[j + 1] + 1..].starts_with(failure)
                    || words[j + 1] != "("
                    || words[j + 2..ends[j + 1]] != lex(&args)?
                {
                    return Err(format!("Wrong {op} guard for {k} in {phase}"));
                }
                if self.registered.contains(k) && matches!(op, LIVE | SAMPLE) {
                    if phase == CHECK && !words[..j].ends_with(&registered_check) {
                        return Err("Missing registered sample slot guard".into());
                    }
                    if phase == SAVE && !words[..j].ends_with(&registered_live) {
                        return Err("Sample outside live registered capture".into());
                    }
                }
            }
        }
        if let Some((phase, k, op)) = self.calls.keys().min() {
            return Err(format!("Missing decoration guard {op} for {k} in {phase}"));
        }
        Ok(())
    }
}

pub fn verify(
    words: &[&str],
    rows: &[String],
    raw: &Raw,
    split: &Routes,
    forms_only: bool,
) -> Check<()> {
    let ends = endpoints(words)?;
    forms(words, &ends, rows, raw, split)?;
    if forms_only {
        return Ok(());
    }
    super::clicks::verify(words, &ends, rows)?;
    let mut plan = Plan::default();
    let history = records(rows, "Displaced48")
        .filter_map(|r| r.get(1).map(|p| key(p, "Control")))
        .collect();
    let projected = plan.controls(rows, raw, split, &history)?;
    plan.samples(rows, raw, &projected, &history)?;
    plan.verify(words, &ends)
}

// Recovery reports paths from the primary AST. A split child may only
// inherit the stock recipe if neither endpoint escapes through an include.
pub type Decoration = (String, String, Vec<String>);
pub fn profile<'a>(kind: &'a str, effects: &str) -> &'a str {
    if kind == "Label" {
        let ops = csv(effects);
        if [
            "AnimatedWriteout",
            "CaptionClock",
            "libNtve_gf_SetDialogItemText",
        ]
        .iter()
        .all(|op| ops.contains(*op))
            && ops.iter().all(|op| {
                matches!(
                    op.as_str(),
                    "AnimatedWriteout"
                        | "CaptionClock"
                        | "libNtve_gf_SetDialogItemText"
                        | "DialogControlSetPositionRelative"
                )
            })
        {
            return "TimedLabel";
        }
    }
    kind
}
pub fn bind(
    facts: Vec<Decoration>,
    rows: &[String],
    raw: &Routes,
    links: &Routes,
    displaced: &Names,
    includes: &Names,
) -> Check<(Routes, Vec<String>)> {
    let split: HashSet<_> = records(rows, "SplitChild48")
        .filter_map(|row| match row.as_slice() {
            ["Control", path, ..] => Some(*path),
            _ => None,
        })
        .collect();
    let mut profiles = Routes::new();
    let mut evidence = Vec::new();
    for (path, kind, writes) in facts {
        if !split.contains(path.as_str()) || displaced.contains(&path) || includes.contains(&path) {
            continue;
        }
        let parent = links
            .get(&path)
            .ok_or_else(|| format!("Missing split control owner {path}"))?;
        if includes.contains(parent)
            || raw.get(&path) != Some(&format!("c_triggerControlType{kind}"))
        {
            continue;
        }
        let effects = if writes.is_empty() {
            "constructor".into()
        } else {
            writes.join(",")
        };
        evidence.push(format!(
            "Decoration49\tControl\t{path}\t{parent}\t{kind}\t{effects}"
        ));
        profiles.insert(path, profile(&kind, &effects).to_owned());
    }
    Ok((profiles, evidence))
}

pub fn describe(rows: &[String], profiles: &Routes) -> Vec<(usize, String)> {
    let mut guarded: HashSet<_> = records(rows, "CursorGuard49")
        .filter_map(|r| r.get(1).copied())
        .collect();
    for row in records(rows, "CursorStartup49") {
        if let Some(path) = row.get(1) {
            guarded.remove(path);
        }
    }
    let animated: HashSet<_> = records(rows, "Decoration49")
        .filter(|row| row.iter().any(|v| v.contains("AnimatedWriteout")))
        .filter_map(|r| r.get(1).copied())
        .collect();
    rows.iter().enumerate().filter_map(|(i,row)|{
        let (path,_)=row.strip_prefix("Partial\tControl\t")?.split_once('\t')?;
        let kind=profiles.get(path)?.as_str();
        let checkbox=kind=="CheckBox";
        let writeout=!checkbox && animated.contains(path);
        let cursor=guarded.contains(path);
        let clock=writeout && kind=="TimedLabel";
        let status=if cursor || writeout && !clock{"Partial"}else{"Supported"};
        let mut detail=if checkbox{
            "Stock checkbox with ordered form factory. Mapped checked flag, layout and wildcard callback checked. External bank excluded.".to_owned()
        }else{
            let journal=if kind=="Image"{"Image, tint, tiling and blend journal"}else{"Localized caption journal presence"};
            format!("Stock decoration with separate window and child factories. {journal}, per-seat flags, geometry and owner checked. No direct event bindings.")
        };
        if cursor{detail.push_str(" External call may change dialog cursor.")}
        if clock{detail.push_str(" Caption deadline checked per seat. Text may redraw from the start over the remaining duration.")}
        else if writeout{detail.push_str(" Writeout settings checked. Character position unavailable.")}
        Some((i,format!("{status}\tControl\t{path}\t{detail}")))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_and_writeout_are_independent() {
        let profiles = Routes::from([("caption".into(), "Label".into())]);
        let mut rows = vec![
            "Partial\tControl\tcaption\tinitial".into(),
            "CursorGuard49\tControl\tcaption\towner".into(),
            "Decoration49\tControl\tcaption\towner\tLabel\tAnimatedWriteout".into(),
        ];
        let first = describe(&rows, &profiles);
        assert!(
            first[0].1.starts_with("Partial\t")
                && first[0].1.contains("cursor")
                && first[0].1.contains("Character position")
        );
        rows.push("CursorStartup49\tControl\tcaption\towner".into());
        let next = describe(&rows, &profiles);
        assert!(next[0].1.starts_with("Partial\t") && !next[0].1.contains("cursor"));
    }
    #[test]
    fn properties_only_accepted_in_the_correct_scope() {
        let mut plan = Plan::default();
        plan.add(CHECK, "\"A1\"", DECOR, "k,0,0,t,true".into())
            .unwrap();
        let code = r#"bool UMS_AutoCheckFields(){ k="A1"; if(!UMSF49_Decoration(k,0,0,t,true)){return false;} }"#;
        for change in [
            code.replace("k=", "other="),
            code.replace("A1", "A2"),
            code.replace("!UMSF", "UMSF"),
            code.replace("CheckFields", "Save"),
            code.replace("return false;", "return true;"),
        ] {
            let words = lex(&change).unwrap();
            assert!(plan
                .clone()
                .verify(&words, &endpoints(&words).unwrap())
                .is_err())
        }
        let words = lex(code).unwrap();
        plan.verify(&words, &endpoints(&words).unwrap()).unwrap();
    }
}
