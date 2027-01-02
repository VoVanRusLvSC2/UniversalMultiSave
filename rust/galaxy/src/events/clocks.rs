//! Match periodic and elapsed events to their exact editor reference.
//! The Recovery owner graph includes indirect callers and recursive helpers.
use super::Output;
use crate::{
    frames::registrations::{declarations, patch},
    keys::fingerprint,
    recovery::Error,
    source::ScalarText,
    templates::{fill, sections},
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

pub const PERIODIC: &str = "TriggerAddEventTimePeriodic";
pub const ELAPSED: &str = "TriggerAddEventTimeElapsed";
const LIMIT: usize = 768;
const PREFIX: &str = "void ";
static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("ClockBindings")));

pub type Periodic = (usize, usize, String, bool, String);
pub type Span = (usize, usize, String);
pub struct Registration {
    pub owner: usize,
    pub method: String,
    pub handle: Option<String>,
    pub callback: Option<String>,
    pub args: Vec<String>,
    pub line: usize,
}

#[derive(Default)]
pub struct Tree {
    pub functions: Vec<Span>,
    pub calls: Vec<(usize, String)>,
    pub registrations: Vec<Registration>,
}

pub struct EventRef {
    pub native: String,
    pub unique: bool,
    pub parameter_count: usize,
    pub imported: bool,
}

#[derive(Default)]
pub struct Editor {
    pub triggers: HashMap<String, Vec<EventRef>>,
    pub params: HashSet<String>,
}

pub type GuiChange = (String, usize, Option<(String, String)>);
#[derive(Default)]
pub struct Plan {
    pub output: Output,
    pub changes: Vec<GuiChange>,
    pub keys: BTreeMap<String, String>,
    pub ai_clocks: BTreeMap<String, String>,
}

pub fn names(code: &str) -> Result<Vec<String>, String> {
    let mut names: Vec<_> = declarations(code)?
        .into_iter()
        .filter(|(k, _)| k.starts_with("gt_"))
        .collect();
    names.sort_by_key(|row| row.1);
    Ok(names.into_iter().map(|(k, _)| k).collect())
}

#[derive(Default)]
struct Graph<'a> {
    functions: HashMap<&'a str, Vec<(usize, usize)>>,
    handlers: Vec<&'a str>,
    callers: HashMap<&'a str, Vec<&'a str>>,
    sources: HashMap<&'a str, Vec<&'a Registration>>,
    factories: HashMap<&'a str, Vec<(&'a str, Option<&'a str>)>>,
}

impl<'a> Graph<'a> {
    fn new(tree: &'a Tree) -> Self {
        let mut graph = Self::default();
        for (start, end, name) in &tree.functions {
            let spans = graph.functions.entry(name).or_default();
            if spans.is_empty() && name.starts_with("gt_") && name.ends_with("_Func") {
                graph.handlers.push(name);
            }
            spans.push((*start, *end));
        }
        let owner = |i: usize| tree.functions.get(i).map(|row| row.2.as_str());
        for (index, target) in &tree.calls {
            if let Some(name) = owner(*index) {
                graph.callers.entry(target).or_default().push(name);
            }
        }
        for event in &tree.registrations {
            let Some(name) = owner(event.owner) else {
                continue;
            };
            match event.method.as_str() {
                PERIODIC | ELAPSED => graph.sources.entry(name).or_default().push(event),
                "TriggerCreate" => {
                    if let Some(handle) = event.handle.as_deref() {
                        graph
                            .factories
                            .entry(handle)
                            .or_default()
                            .push((name, event.callback.as_deref()));
                    }
                }
                _ => {}
            }
        }
        graph
    }

    fn ancestors(&self, roots: &[&'a str]) -> HashSet<&'a str> {
        let mut reached = HashSet::new();
        let mut queue = roots.to_vec();
        while let Some(node) = queue.pop() {
            if reached.insert(node) {
                if let Some(parents) = self.callers.get(node) {
                    queue.extend(parents);
                }
            }
        }
        reached
    }
}

fn reason(sites: &[&Registration]) -> &'static str {
    let [site] = sites else {
        return "multiple or unresolved periodic calls";
    };
    let [_, period, clock] = site.args.as_slice() else {
        return "unknown periodic signature";
    };
    if !matches!(clock.as_str(), "c_timeGame" | "c_timeReal" | "c_timeAI") {
        return "dynamic clock type";
    }
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    if !period
        .split_once('.')
        .map_or_else(|| digits(period), |(a, b)| digits(a) && digits(b))
    {
        "computed period, requires capture at registration"
    } else if period.parse::<f64>().is_ok_and(|v| v <= 0.0) {
        "zero period, engine tick event"
    } else {
        "conditional or ambiguous registration"
    }
}

fn native(once: bool) -> &'static str {
    if once {
        "BF7A3439"
    } else {
        "6D565EB4"
    }
}

fn key(name: &str, period: &str, once: bool) -> String {
    let prefix = if once { "OnceClock" } else { "WaveClock" };
    format!(
        "{prefix}{}",
        &fingerprint(&format!("{name}_{period}"))[..14]
    )
}

pub fn plan<E>(
    code: &str,
    tree: &Tree,
    mut gui: Editor,
    startup: Option<&HashSet<String>>,
    mut analyze: impl FnMut(&str, &str, &str) -> Result<Option<Periodic>, E>,
) -> Result<Plan, Error<E>> {
    let graph = Graph::new(tree);
    let wave = graph.ancestors(&[
        "AIAttackWaveSend",
        "AIWaveSend",
        "AIWaveSetType",
        "AIWaveSetTarget",
    ]);
    let readers = graph.ancestors(&["EventTimer"]);
    let targets = if startup.is_some() {
        names(code)
            .map_err(Error::Invalid)?
            .into_iter()
            .collect::<HashSet<_>>()
    } else {
        HashSet::new()
    };
    let text = ScalarText::new(code);
    let limit = code.chars().count();
    let mut plan = Plan::default();
    let out = &mut plan.output;
    let mut pending = 0;
    let mut any_once = false;
    let mut installs = Vec::new();
    let mut edits = Vec::new();
    // The site parser sees only the initializer. Check for map declarations
    // in the complete source before treating the AI domain as a constant.
    let ai_shadowed = if code.contains("c_timeAI") {
        let syntax = crate::calls::Syntax::parse(code).map_err(Error::Invalid)?;
        syntax.items.windows(2).any(|w| {
            w[1].text == "c_timeAI" && (w[0].kind == crate::Kind::Name || w[0].text == "]")
        })
    } else {
        false
    };
    for &handler in &graph.handlers {
        let name = handler.strip_suffix("_Func").unwrap();
        let init = format!("{name}_Init");
        let sources = graph
            .sources
            .get(init.as_str())
            .map_or(&[][..], Vec::as_slice);
        let once = sources.len() == 1 && sources[0].method == ELAPSED;
        let method = if once { ELAPSED } else { PERIODIC };
        let category = if once {
            "ElapsedClock"
        } else if wave.contains(handler) {
            "AttackClock"
        } else {
            "PeriodicClock"
        };
        if !sources.is_empty() && graph.functions.contains_key(method) {
            out.retain(category, name, "shadowed native");
            continue;
        }
        let event = if let Some(entry) = startup {
            if sources.is_empty() {
                continue;
            }
            let creators = graph.factories.get(name).map_or(&[][..], Vec::as_slice);
            if !entry.contains(&init)
                || !targets.contains(name)
                || creators != [(init.as_str(), Some(handler))]
            {
                out.retain(category, name, "unproven startup or trigger owner");
                continue;
            }
            None
        } else {
            let Some(events) = gui.triggers.get(name) else {
                continue;
            };
            let mut matching = events
                .iter()
                .enumerate()
                .filter(|(_, r)| r.native == native(once));
            let Some(reference) = matching.next() else {
                continue;
            };
            if matching.next().is_some() {
                out.retain(category, name, "multiple periodic sources");
                continue;
            }
            Some(reference)
        };
        let spans = graph
            .functions
            .get(init.as_str())
            .map_or(&[][..], Vec::as_slice);
        if spans.len() != 1 || graph.functions[handler].len() != 1 || readers.contains(handler) {
            out.retain(category, name, "ambiguous initializer or timer context");
            continue;
        }
        let (start, stop) = spans[0];
        if start > stop || stop > limit || !text.slice(start, stop).starts_with(&init) {
            return Err(Error::Invalid(format!(
                "Invalid initializer span for {name}"
            )));
        }
        let fragment = format!("{PREFIX}{}", text.slice(start, stop));
        let line = sources
            .first()
            .map_or_else(|| "?".to_string(), |s| s.line.to_string());
        let Some((a, b, period, computed, domain)) =
            analyze(&fragment, name, method).map_err(Error::Host)?
        else {
            out.retain(category, name, &format!("{}, line {line}", reason(sources)));
            continue;
        };
        if domain == "c_timeAI" && (ai_shadowed || computed) {
            out.retain(category, name, "unproven AI clock domain or interval");
            continue;
        }
        if installs.len() >= LIMIT {
            out.retain(category, name, "clock budget");
            continue;
        }
        if a < PREFIX.len() || b < a || b - PREFIX.len() > stop - start {
            return Err(Error::Invalid(format!("Invalid timer statement in {init}")));
        }
        let key = key(name, &period, once);
        let slot = pending.to_string();
        let values = [
            ("name", name),
            ("slot", slot.as_str()),
            ("period", &period),
            ("key", &key),
            ("domain", &domain),
        ];
        let mut replacement = String::new();
        if computed {
            let pid = key[key.len() - 8..].to_ascii_uppercase();
            let Some((index, _)) = event.filter(|(_, r)| {
                r.unique && !r.imported && r.parameter_count == 2 && gui.params.insert(pid.clone())
            }) else {
                out.retain(
                    category,
                    name,
                    &format!("computed period, missing unique GUI event, line {line}"),
                );
                continue;
            };
            let expression = fill(PARTS["prepare"], &values);
            replacement = fill(PARTS["timer"], &[("name", name), ("prepare", &expression)]);
            plan.changes
                .push((name.into(), index, Some((pid, expression))));
            pending += 1;
        } else if let Some((index, _)) = event {
            plan.changes.push((name.into(), index, None));
        }
        let mode = match (computed, once) {
            (true, true) => "deadline",
            (true, false) => "computed",
            (false, true) => "elapsed",
            (false, false) => "periodic",
        };
        any_once |= once;
        installs.push(fill(PARTS[mode], &values));
        edits.push((
            start + (a - PREFIX.len()),
            start + (b - PREFIX.len()),
            replacement,
        ));
        if domain == "c_timeAI" {
            plan.ai_clocks.insert(name.into(), key.clone());
        }
        plan.keys.insert(name.into(), key);
        if domain != "c_timeGame" {
            out.diagnostics
                .push_str(&format!("ClockDomain\t{domain}\t{name}\n"))
        }
        let detail = if computed { "computed" } else { &period };
        out.diagnostics
            .push_str(&format!("{category}\t{detail}\t{name}\n"));
    }
    out.code = patch(code, edits).map_err(Error::Invalid)?;
    if !installs.is_empty() {
        if pending > 0 {
            out.runtime
                .push_str(&galaxy!("ComputedClocks").replace("@COUNT@", &pending.to_string()));
        }
        if any_once {
            out.runtime.push_str(galaxy!("ElapsedEvents"));
            out.runtime.push('\n');
        }
        out.runtime.push_str(galaxy!("PeriodicEvents"));
        out.runtime.push_str(&installs.join("\n"));
        out.runtime.push_str("\n}\n");
    }
    Ok(plan)
}
