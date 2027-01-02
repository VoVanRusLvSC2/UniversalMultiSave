//! Join real constructor call positions, getter destinations and effects from
//! Recovery. A path hint or a nearby DialogCreate alone proves none of these.
use super::super::super::live_windows::destination;
use super::{declaration, Window};
use serde_json::Value;
// Diagnostics are opt-in. The same failed join must always leave the
// original fallback in place, even when running a batch audit.
macro_rules! trace {
    ($($arg:tt)*) => {
        if std::env::var_os("UMS_WINDOW_PROOF_TRACE").is_some() {
            eprintln!("startup-window: {}", format_args!($($arg)*));
        }
    };
}
mod active;
mod anchored_grid;
mod anonymous;
pub(super) use active::Group;
mod borrows;
mod children;
mod consumers;
mod custom;
mod image;
mod indexed;
mod loop_cells;
mod players;
mod publisher;
mod relative;
mod shared_parent;
mod startup_chain;
mod stock;
use std::collections::{BTreeMap, HashMap, HashSet};
use ums_galaxy::{
    effects::{self, Effects},
    inventory::{dialog_projection, domains::root},
    tokens,
    transfer::Names,
    Token,
};

pub(super) struct Index<'a> {
    pub(super) menu_handler: Option<&'a str>,
    terms: Vec<Token<'a>>,
    widgets: &'a Value,
    functions: &'a [Value],
    calls: BTreeMap<usize, &'a Value>,
    init: HashMap<&'a str, &'a str>,
    writes: HashMap<String, Vec<usize>>,
    suspended: Names,
    retained: bool,
    // A single, pre-validated setter at the publication boundary. All other
    // cursor consumers still have to pass the normal lifetime proof.
    anchor_site: Option<usize>,
}

fn rows<'a>(w: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    w[key].as_array().into_iter().flatten()
}

fn offset(value: &Value) -> Option<usize> {
    usize::try_from(value.as_u64()?).ok()
}

fn simple_setup(name: &str) -> bool {
    matches!(
        name,
        "DialogLastCreated"
            | "DialogSetImage"
            | "DialogSetImageVisible"
            | "DialogSetVisible"
            | "DialogSetFullscreen"
            | "DialogSetSize"
            | "DialogSetPosition"
            | "DialogSetEnabled"
            | "PlayerGroupAll"
            | "PlayerGroupSingle"
            | "DialogControlLastCreated"
            | "DialogControlSetVisible"
            | "DialogControlSetFullDialog"
            | "DialogControlSetSize"
            | "DialogControlSetPosition"
            | "DialogControlCreate"
            | "PortraitLastCreated"
            | "PortraitGetTriggerControl"
            | "PortraitSetModel"
            | "PortraitSetBorderVisible"
            | "PortraitSetRenderType"
            | "FixedToInt"
            | "StringExternal"
            | "StringToText"
            | "Color"
            | "ColorWithAlpha"
            | "libNtve_gf_CreateDialogItemImage"
            | "libNtve_gf_CreateDialogItemLabel"
            | "libNtve_gf_CreateDialogItemButton"
    )
}

impl<'a> Index<'a> {
    pub(super) fn new(source: &'a str, tree: &'a Value, initializers: &'a Value) -> Option<Self> {
        let w = &tree["widgets"];
        if !tree["errors"].as_array()?.is_empty()
            || w["unknownRetirement"] == true
            || w["opaqueRetirement"] == true
            || rows(w, "widgetRetirements").any(|r| {
                r[1] == "DialogDestroy" && r[0].as_str().is_none_or(|s| s.contains('?') || s == "*")
            })
        {
            return None;
        }
        // Recovery sets 'all' even for scratch controls created and
        // discarded within a single block. Only its explicit scratchRelease
        // proof can separate those from wildcard and opaque destruction.
        if w["all"] == true
            && !(w["unknownRetirement"] == false
                && rows(w, "widgetRetirements")
                    .any(|r| r[0] == "?" && r[1] == "DialogControlDestroy"))
        {
            return None;
        }
        let functions = tree["functions"].as_array()?;
        let mut graph: Vec<effects::Summary> = functions
            .iter()
            .map(|f| Some((f[2].as_str()?.to_owned(), Vec::new(), false)))
            .collect::<Option<_>>()?;
        let mut suspended = Effects::catalog().wait_names().clone();
        suspended.extend(
            [
                "TriggerExecute",
                "TriggerExecuteWait",
                "TriggerWaitForCompletion",
                "libNtve_gf_TriggerExecuteByName",
                "TransmissionSendForPlayerSelect",
                "TransmissionSendForPlayer",
                "UMS_FilmCampaign",
            ]
            .map(str::to_owned),
        );
        let mut calls = BTreeMap::new();
        for call in tree["calls"].as_array()? {
            calls.insert(offset(&call[0])?, call);
            let name = call[3].as_str()?;
            if name.starts_with("WaitFor") {
                suspended.insert(name.to_owned());
            }
            if let Some(owner) = offset(&call[2]).and_then(|i| graph.get_mut(i)) {
                owner.1.push(name.to_owned());
                owner.2 |= suspended.contains(name);
            }
            if call[3] == "DialogDestroyAll" {
                return None;
            }
        }
        suspended.extend(effects::suspending(&graph));
        let terms = tokens(source).collect::<Result<Vec<_>, _>>().ok()?;
        let mut writes: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, t) in terms.iter().enumerate() {
            if t.text == "=" {
                if let Some(path) = destination(&terms, i) {
                    writes.entry(path).or_default().push(i);
                }
            }
        }
        let mut init = HashMap::new();
        for row in initializers.as_array()? {
            let handler = row[1].as_str()?;
            if init.insert(handler, row[0].as_str()?).is_some() {
                init.insert(handler, "");
            }
        }
        // A retained destroy must be exactly the supplied hide-only helper.
        let hides = functions
            .iter()
            .filter(|r| r[2] == "UMSL47_HideDialog")
            .map(|r| Some((offset(&r[0])?, offset(&r[1])?)))
            .collect::<Option<Vec<_>>>()?;
        if !hides.is_empty() && !dialog_projection::retained(source, &hides) {
            return None;
        }
        Some(Self {
            terms,
            widgets: w,
            functions,
            calls,
            init,
            writes,
            suspended,
            retained: !hides.is_empty(),
            menu_handler: None,
            anchor_site: None,
        })
    }

    fn at(&self, index: usize) -> &str {
        self.terms.get(index).map_or("", |t| t.text)
    }
    fn position(&self, pos: usize) -> Option<usize> {
        self.terms.binary_search_by_key(&pos, |t| t.start).ok()
    }

    // The occupancy mask is a contract with the packed map, not simply a
    // count of publications. Tie every axis of a possibly nested record to
    // the actual left-hand side at this exact getter position.
    fn literal_destination(&self, getter: usize, axes: &[usize]) -> Option<()> {
        let mut i = self.position(getter)?.checked_sub(1)?;
        if self.at(i) != "=" {
            return None;
        }
        for &expected in axes.iter().rev() {
            while i >= 2 && self.at(i - 2) == "." {
                i -= 2;
            }
            if i < 3
                || self.at(i - 1) != "]"
                || self.at(i - 3) != "["
                || self.at(i - 2).parse::<usize>().ok()? != expected
            {
                return None;
            }
            i -= 3;
        }
        Some(())
    }

    // Reject a second registration, explicit run, copied trigger, shadowed
    // callback or bypass of the normal map-initializer path.
    fn init_handler(&self, handler: &str, imports: &Names) -> Option<()> {
        self.init_except(handler, imports, None)
    }

    fn init_except(
        &self,
        handler: &str,
        imports: &Names,
        retired_run: Option<usize>,
    ) -> Option<()> {
        let trigger = *self.init.get(handler)?;
        if trigger.is_empty() || imports.contains(trigger) || imports.contains(handler) {
            return None;
        }
        let mut counts = [0usize; 3];
        let callback = format!("\"{handler}\"");
        for (i, t) in self.terms.iter().enumerate() {
            if t.text == trigger {
                if retired_run == Some(i) {
                    continue;
                }
                if i > 0 && self.at(i - 1) == "trigger" && self.at(i + 1) == ";" {
                    continue;
                }
                if self.at(i + 1) == "="
                    && self.at(i + 2) == "TriggerCreate"
                    && self.at(i + 3) == "("
                    && self.at(i + 4) == callback
                    && self.at(i + 5) == ")"
                    && self.at(i + 6) == ";"
                {
                    counts[0] += 1;
                } else if i > 1
                    && self.at(i - 2) == "TriggerAddEventMapInit"
                    && self.at(i - 1) == "("
                    && self.at(i + 1) == ")"
                {
                    counts[1] += 1;
                } else if self.menu_handler == Some(handler)
                    && i > 1
                    && self.at(i - 2) == "TriggerEnable"
                    && self.at(i - 1) == "("
                    && self.at(i + 1) == ","
                    && self.at(i + 2) == "false"
                    && self.at(i + 3) == ")"
                    && self.at(i + 4) == ";"
                {
                    // This private MapInit can only be disabled after startup.
                    continue;
                } else {
                    return None;
                }
            } else if t.text == callback {
                counts[2] += 1;
            } else if t.text == handler && (i == 0 || self.at(i - 1) != "bool") {
                return None;
            }
        }
        (counts == [1, 1, 1]).then_some(())
    }

    // One top-level creation with no branches or calls into map code. This
    // also covers a user's void wrapper around a preset window.
    fn direct_factory(&self, name: &str, imports: &Names) -> Option<()> {
        if imports.contains(name) {
            return None;
        }
        let mut definitions = self.functions.iter().filter(|r| r[2] == name);
        if name == "DialogCreate" {
            return definitions.next().is_none().then_some(());
        }
        let function = definitions.next()?;
        if definitions.next().is_some() {
            return None;
        }
        let start = offset(&function[0])?;
        let end = offset(&function[1])?;
        let mut count = 0;
        for (_, call) in self.calls.range(start..end) {
            let name = call[3].as_str()?;
            if name == "DialogCreate" && call[4] == 6 {
                count += 1;
            } else if !simple_setup(name) || imports.contains(name) {
                return None;
            }
        }
        let body =
            &self.terms[self.position(start)?..self.terms.partition_point(|t| t.start < end)];
        (count == 1
            && !body.iter().any(|t| {
                matches!(
                    t.text,
                    "if" | "switch" | "while" | "for" | "do" | "return" | "?" | "&&" | "||"
                )
            }))
        .then_some(())
    }

    fn site(&self, getter: usize, owners: &HashSet<usize>, imports: &Names) -> Option<usize> {
        let call = self.calls.get(&getter)?;
        if call[3] != "DialogLastCreated" || call[4] != 0 {
            return None;
        }
        let function = self.functions.get(offset(&call[2])?)?;
        let handler = function[2].as_str()?;
        let start = offset(&function[0])?;
        if start >= getter || getter >= offset(&function[1])? {
            return None;
        }
        let (&origin, ctor) = self
            .calls
            .range(start..getter)
            .rev()
            .find(|(pos, _)| owners.contains(*pos))?;
        let name = ctor[3].as_str()?;
        self.direct_factory(name, imports).or_else(|| {
            trace!("{handler}: unproved constructor {name} at {origin}");
            None
        })?;
        if name == "DialogCreate" && ctor[4] != 6 {
            return None;
        }
        if self.init.contains_key(handler) {
            self.init_prefix(function, origin, getter, imports)
                .or_else(|| {
                    trace!("{handler}: conditional or suspended prefix before {getter}");
                    None
                })?;
        } else {
            // The assignment may be inside the factory instead of immediately
            // after it. In that case prove both frames, including cursor uses
            // in the caller after control returns.
            if name != "DialogCreate" {
                return None;
            }
            self.publisher(function, getter, imports)?;
        }
        // Reject e.g. a second constructor or a helper between publication
        // and the getter even when both were in the same basic block.
        for (&pos, nested) in self.calls.range(origin + 1..getter) {
            let name = nested[3].as_str()?;
            if matches!(name, "PlayerGroupCount" | "PlayerGroupActive")
                && self.active_measure(origin, pos, imports).is_some()
            {
                continue;
            }
            if !simple_setup(name) || imports.contains(name) {
                trace!("{handler}: interposed call {name} before {getter}");
                return None;
            }
        }
        Some(origin)
    }

    // Both calls finish before DialogCreate publishes the window. They
    // neither yield nor change the creation cursor. The fixed-window codec
    // still saves and verifies actual width/height, never a recomputed count.
    fn active_measure(&self, origin: usize, pos: usize, imports: &Names) -> Option<()> {
        let ctor = self.calls.get(&origin)?;
        if ctor[3] != "DialogCreate" || ctor[4] != 6 {
            return None;
        }
        let mut start = self.position(pos)?;
        if self.at(start) == "PlayerGroupActive" {
            start = start.checked_sub(2)?;
        }
        let pair = self.terms.get(start..start + 6)?;
        if !pair.iter().map(|t| t.text).eq([
            "PlayerGroupCount",
            "(",
            "PlayerGroupActive",
            "(",
            ")",
            ")",
        ]) || pair[5].end >= offset(&ctor[1])?
            || self
                .terms
                .get(self.position(origin)? + 2..start)?
                .iter()
                .filter(|t| t.text == ",")
                .count()
                > 1
        {
            return None;
        }
        for (index, close, arity) in [(0, 5, 1), (2, 4, 0)] {
            let token = &pair[index];
            let call = self.calls.get(&token.start)?;
            if call[3] != token.text
                || call[4] != arity
                || call[2] != ctor[2]
                || offset(&call[1])? != pair[close].end
                || imports.contains(token.text)
                || self.functions.iter().any(|f| f[2] == token.text)
            {
                return None;
            }
        }
        Some(())
    }

    fn init_prefix(
        &self,
        function: &Value,
        origin: usize,
        end: usize,
        imports: &Names,
    ) -> Option<()> {
        self.init_handler(function[2].as_str()?, imports)
            .or_else(|| {
                trace!("{}: ambiguous registration", function[2]);
                None
            })?;
        let start = offset(&function[0])?;
        if !(start < origin && origin < end && end < offset(&function[1])?) {
            return None;
        }
        // A Wait inside a helper can split initialization just as a direct
        // one can. Only calls before this boundary matter to availability.
        for (&pos, earlier) in self.calls.range(start..end) {
            let name = earlier[3].as_str()?;
            if imports.contains(name) {
                trace!("{}: imported action {name}", function[2]);
                return None;
            }
            // Only the already inspected publishing frame may end in a
            // detached refresh. Suspended predecessors remain a hard stop.
            if self.suspended.contains(name)
                && !(pos == origin
                    && self
                        .anchor_site
                        .and_then(|site| self.calls.get(&site))
                        .and_then(|site| offset(&site[2]))
                        .and_then(|owner| self.functions.get(owner))
                        .is_some_and(|factory| factory[2] == name))
                && !(pos < origin && self.detached_action(pos, earlier))
            {
                trace!("{}: potential yield in {name} at {pos}", function[2]);
                return None;
            }
        }
        let mut depth = 0;
        let a = self.position(start)?;
        let b = self.position(origin)?;
        let c = self.position(end)?;
        if !(a < b && b < c)
            || !matches!(self.at(b - 1), "{" | ";" | "}")
            || ![1, 2, 4, 5, 7, 8]
                .map(|i| self.at(a + i))
                .eq(&["(", "bool", ",", "bool", ")", "{"])
        {
            return None;
        }
        let run_actions = self.at(a + 6);
        for i in a..c {
            match self.at(i) {
                "{" => depth += 1,
                "}" => depth -= 1,
                "Wait" => return None,
                "if" | "while" | "switch" | "for" | "do" | "?" if i >= b => return None,
                "return"
                    if !(i >= 6
                        && self.terms[i - 6..i].iter().map(|t| t.text).eq([
                            "if",
                            "(",
                            "!",
                            run_actions,
                            ")",
                            "{",
                        ])
                        && self.at(i + 1) == "true"
                        && self.at(i + 2) == ";"
                        && self.at(i + 3) == "}") =>
                {
                    return None
                }
                _ => {}
            }
            if i >= b && depth != 1 {
                return None;
            }
        }
        Some(())
    }

    // A non-waiting trigger launch before allocation doesn't suspend this
    // initializer. Use the same argument positions and literal-false rule as
    // the frame compiler. Keep this site-specific: neither another launch in
    // this function nor a call interposed before publication is exempt.
    fn detached_action(&self, pos: usize, call: &Value) -> bool {
        let Some(
            name @ ("TriggerExecute"
            | "TransmissionSendForPlayer"
            | "TransmissionSendForPlayerSelect"
            | "libNtve_gf_TriggerExecuteByName"),
        ) = call[3].as_str()
        else {
            return false;
        };
        if self.functions.iter().any(|f| f[2] == name) {
            return false;
        }
        let Some(end) = offset(&call[1]) else {
            return false;
        };
        let Some(first) = self.position(pos) else {
            return false;
        };
        let stop = self.terms.partition_point(|t| t.start < end);
        if first + 2 >= stop
            || self.at(first) != name
            || self.at(first + 1) != "("
            || self.at(stop - 1) != ")"
            || self.terms[stop - 1].end != end
            || self.at(stop) != ";"
        {
            return false;
        }
        // Token offsets are Unicode scalars, not byte offsets. Only lex the
        // small call fragment again, including its nested arguments.
        let action = self.terms[first..stop]
            .iter()
            .map(|t| t.text)
            .collect::<Vec<_>>()
            .join(" ");
        Effects::catalog()
            .wait_calls(&action)
            .is_ok_and(|waits| waits.is_empty())
    }

    pub(super) fn prove(&self, path: &str, sizes: &[usize], imports: &Names) -> Option<Window> {
        let (window, aliases) = self.classify(path, sizes, imports)?;
        aliases.is_empty().then_some(window)
    }

    // Two consecutive getters can publish one native window under a scalar
    // and a menu slot. This identifies a candidate only. The roster pass
    // must independently claim the scalar and every publication of the slot.
    fn mirror(
        &self,
        path: &str,
        getter: usize,
        owners: &HashSet<usize>,
    ) -> Option<(usize, String)> {
        let base = path.strip_suffix("[i0]")?;
        let i = self.position(getter)?;
        let statement = self.terms.get(i.checked_sub(12)?..i)?;
        let owner = statement[1].text;
        if !statement[..7].iter().map(|t| t.text).eq([
            ";",
            owner,
            "=",
            "DialogLastCreated",
            "(",
            ")",
            ";",
        ]) || statement[7].text != base
        {
            return None;
        }
        let (&origin, ctor) = self
            .calls
            .range(..getter)
            .rev()
            .find(|(pos, _)| owners.contains(*pos))?;
        if ctor[3] != "DialogCreate"
            || ctor[4] != 6
            || offset(&ctor[1])? != self.terms[i.checked_sub(13)?].end
        {
            return None;
        }
        for at in [statement[3].start, getter] {
            let call = self.calls.get(&at)?;
            if call[3] != "DialogLastCreated" || call[4] != 0 || call[2] != ctor[2] {
                return None;
            }
        }
        Some((origin, owner.to_owned()))
    }

    pub(super) fn classify(
        &self,
        path: &str,
        sizes: &[usize],
        imports: &Names,
    ) -> Option<(Window, BTreeMap<usize, String>)> {
        let family = declaration(path);
        let w = self.widgets;
        trace!("{path}: testing {sizes:?}");
        if imports.contains(root(path))
            || imports.contains("DialogLastCreated")
            || ["invalidWrites", "destroyed"]
                .iter()
                .any(|k| rows(w, k).any(|r| r == &family))
            || ["unboundChildren", "widgetRetirements", "unprovenGetters"]
                .iter()
                .any(|k| rows(w, k).any(|r| r[0] == family))
        {
            trace!("{path}: unresolved origin, retirement or external reference");
            return None;
        }
        let mut effects = rows(w, "windowEffects").filter(|r| r[0] == family);
        let record = effects.next().or_else(|| {
            trace!("{path}: missing window effects");
            None
        })?;
        let escapes = record[4].as_array()?;
        for effect in escapes {
            let method = effect.as_str()?;
            let proved = if method == "DialogSetPositionRelative" && self.anchor_site.is_some() {
                // The only allowed use as a child has already been resolved.
                Some(())
            } else if method == "BinaryExpression" {
                self.borrowed_only(&family, imports)
            } else {
                self.prove_consumer(&family, method, imports)
            };
            proved.or_else(|| {
                trace!("{path}: unproved consumer {method}");
                None
            })?;
        }
        // The event-owner comparison never retains the ID. It is valid
        // only for an unshadowed synchronous event and the same startup
        // window. The surface codec saves and verifies background flag 9.
        let native =
            |name: &str| !imports.contains(name) && !self.functions.iter().any(|f| f[2] == name);
        if effects.next().is_some()
            || record[2].as_array()?.iter().any(|n| {
                if n == "EventDialogOwnerRead" {
                    return !native("DialogControlGetDialog") || !native("EventDialogControl");
                }
                if n == "DialogSetImageVisible" {
                    return !native("DialogSetImageVisible") || !native("DialogIsImageVisible");
                }
                !matches!(
                    n.as_str(),
                    Some(
                        "DialogSetVisible"
                            | "DialogIsVisible"
                            | "DialogGetWidth"
                            | "DialogGetHeight"
                            | "DialogSetEnabled"
                            | "DialogSetSize"
                            | "DialogSetPosition"
                            | "DialogSetTransparency"
                            | "DialogGetTransparency"
                    )
                )
            })
        {
            return None;
        }
        for child in record[3].as_array()? {
            match child.as_str()? {
                "libNtve_gf_CreateDialogItemLabel"
                | "libNtve_gf_CreateDialogItemImage"
                | "libNtve_gf_CreateDialogItemButton" => {}
                "DialogControlCreate" => {
                    self.prove_consumer(&family, "DialogControlCreate", imports)?
                }
                _ => return None,
            }
        }
        let sites = rows(w, "assignmentAxes")
            .filter(|r| r[0] == family)
            .collect::<Vec<_>>();
        let owner_rows = rows(w, "widgetOwners")
            .filter(|r| r[0] == family && r[1] == "Dialog")
            .collect::<Vec<_>>();
        if sites.is_empty()
            || sites.len() != offset(&record[1])?
            || sites.len() != owner_rows.len()
            || sites.len() > 64
        {
            trace!(
                "{path}: effects {}, sites {}, creators {}",
                record[1],
                sites.len(),
                owner_rows.len()
            );
            return None;
        }
        let owners = owner_rows
            .iter()
            .map(|r| r[2].as_str()?.strip_prefix('#')?.parse().ok())
            .collect::<Option<HashSet<usize>>>()?;
        let mut used = HashSet::new();
        let mut mirrored = HashSet::new();
        let mut aliases = BTreeMap::new();
        let mut direct = true;
        let mut assignments = HashSet::new();
        let mut slots = BTreeMap::new();
        for site in sites {
            let at = offset(&site[2])?;
            let axes = if site[1].is_null() {
                vec![]
            } else {
                site[1]
                    .as_array()?
                    .iter()
                    .map(|v| v.as_str()?.parse::<usize>().ok())
                    .collect::<Option<Vec<_>>>()?
            };
            if axes.len() != sizes.len()
                || axes.iter().zip(sizes).any(|(i, n)| i >= n)
                || !assignments.insert(at)
            {
                return None;
            }
            self.literal_destination(at, &axes).or_else(|| {
                trace!("{path}: assignment offset {at} does not match axes {axes:?}");
                None
            })?;
            if let [slot] = axes.as_slice() {
                if let Some((origin, owner)) = self.mirror(path, at, &owners) {
                    if !mirrored.insert(origin)
                        || aliases.entry(*slot).or_insert_with(|| owner.clone()) != &owner
                    {
                        return None;
                    }
                    continue;
                }
            }
            let origin = self.site(at, &owners, imports).or_else(|| {
                trace!("{path}: unresolved publication at {at}");
                None
            })?;
            if axes.len() == 1 {
                let i = self.position(at)?;
                direct &= i >= 7
                    && self.at(i - 5) == path.strip_suffix("[i0]").unwrap_or("")
                    && self.at(i - 6) == ";"
                    && self.calls[&origin][3] == "DialogCreate"
                    && offset(&self.calls[&origin][1])? == self.terms[i - 7].end;
            }
            if let Some(previous) = slots.insert(axes, origin) {
                if previous != origin {
                    trace!("{path}: conflicting constructors {previous} and {origin}");
                    return None;
                }
            }
            used.insert(origin);
        }
        if slots.is_empty()
            || used.len() != slots.len()
            || (!aliases.is_empty() && (!direct || assignments.len() != owners.len()))
            || !used.is_disjoint(&mirrored)
            || owners.len() != used.len() + mirrored.len()
            || aliases
                .keys()
                .any(|&slot| slots.contains_key([slot].as_slice()))
        {
            trace!(
                "{path}: inconsistent publications, {} owners, {} slots",
                owners.len(),
                slots.len()
            );
            return None;
        }
        // A proven one-create wrapper also replaces LastCreated. Stop at
        // the next proved invocation in this same family, just as for a
        // native constructor. An unrelated helper is not a boundary.
        let mut ordered = used.into_iter().collect::<Vec<_>>();
        ordered.sort_unstable();
        for (i, &origin) in ordered.iter().enumerate() {
            let function = self.functions.get(offset(&self.calls[&origin][2])?)?;
            let end = offset(&function[1])?;
            if origin >= end {
                return None;
            }
            let end = ordered.get(i + 1).copied().unwrap_or(end).min(end);
            self.cursor(origin, end, &assignments, imports)
                .or_else(|| {
                    trace!("{path}: escaping cursor after {origin}");
                    None
                })?;
        }
        for index in self.writes.get(&family)? {
            let rhs = self.terms.get(index + 1)?;
            if assignments.remove(&rhs.start) {
                if self.at(index + 4) != ";" {
                    return None;
                }
            } else if !(rhs.text == "c_invalidDialogId"
                && self.at(index + 2) == ";"
                && self.functions.iter().any(|f| {
                    f[2] == "InitGlobals"
                        && offset(&f[0]).is_some_and(|p| p < rhs.start)
                        && offset(&f[1]).is_some_and(|p| rhs.start < p)
                }))
            {
                trace!("{path}: extra write of {} at line {}", rhs.text, rhs.line);
                return None;
            }
        }
        if !assignments.is_empty() {
            trace!("{path}: missing writes {assignments:?}");
            return None;
        }
        for origin in slots.values_mut() {
            *origin = self.terms[self.position(*origin)?].line;
        }
        trace!("{path}: verified {slots:?}");
        Some((
            Window {
                slots,
                anchor: None,
            },
            aliases,
        ))
    }
}
