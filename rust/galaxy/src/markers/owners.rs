//! Cross-check the original marker/actor family against the exact generated
//! workers. A proof from another generation must not survive recompilation.
use super::{key, Clock, Clocks};
use crate::{
    calls::Syntax,
    transfer::{registry::layout::declaration, Names},
    Kind,
};
use std::collections::{BTreeMap, HashMap};

#[derive(Default)]
pub struct Evidence {
    pub owners: BTreeMap<String, String>,
    pub verified: Names,
}

#[derive(Default)]
struct Family {
    slots: Names,
    uses: Names,
    drops: HashMap<String, usize>,
}

fn base(path: &str) -> &str {
    path.split(['.', '[']).next().unwrap_or(path)
}

fn path(tree: &Syntax<'_>, start: usize) -> (String, String, usize) {
    let tokens = &tree.items;
    let mut shape = tokens[start].text.to_owned();
    let mut i = start + 1;
    while i + 1 < tokens.len() {
        match tokens[i].text {
            "." if tokens[i + 1].kind == Kind::Name => {
                shape.push('.');
                shape.push_str(tokens[i + 1].text);
                i += 2;
            }
            "[" => {
                shape.push_str("[]");
                i = tree.closes[i] + 1;
            }
            _ => break,
        }
    }
    (tokens[start..i].iter().map(|t| t.text).collect(), shape, i)
}

fn actor_slots(source: &str) -> Names {
    let Ok(tree) = Syntax::parse(source) else {
        return Names::new();
    };
    let mut slots = Names::new();
    let tokens = &tree.items;
    for (i, t) in tokens.iter().enumerate() {
        if !t.text.starts_with("gv_") {
            continue;
        }
        let (field, _, end) = path(&tree, i);
        if end + 3 < tokens.len()
            && tokens[end].text == "="
            && matches!(
                tokens[end + 1].text,
                "ActorLastCreated" | "libNtve_gf_ActorLastCreated"
            )
            && tokens[end + 2].text == "("
            && tokens[end + 3].text == ")"
            && field.split('[').skip(1).all(|s| {
                s.split_once(']')
                    .is_some_and(|(n, _)| n.parse::<usize>().is_ok())
            })
        {
            slots.insert(field);
        }
    }
    slots
}

fn gather(tree: &Syntax<'_>, slots: Names, ping: bool) -> BTreeMap<String, Family> {
    let roots: Names = slots.iter().map(|s| base(s).to_owned()).collect();
    let mut candidates = BTreeMap::<String, Family>::new();
    for field in slots {
        candidates
            .entry(declaration(&field))
            .or_default()
            .slots
            .insert(field);
    }
    let tokens = &tree.items;
    let word = |i: usize| tokens.get(i).map_or("", |t| t.text);
    for (i, t) in tokens.iter().enumerate() {
        if !roots.contains(t.text) || i > 0 && word(i - 1) == "." {
            continue;
        }
        let (field, shape, end) = path(tree, i);
        let Some(family) = candidates.get_mut(&shape) else {
            continue;
        };
        if ping && word(end) == "=" && word(end + 1) == "c_invalidPingId" && word(end + 2) == ";" {
            continue;
        }
        if ping && i >= 2 && word(i - 2) == "PingDestroy" && word(i - 1) == "(" && word(end) == ")"
        {
            *family.drops.entry(field.clone()).or_default() += 1;
        }
        family.uses.insert(field);
    }
    candidates
}

fn complete(tree: &Syntax<'_>, family: &str, slots: &Names) -> bool {
    let Some(name) = family.strip_suffix("[]") else {
        return false;
    };
    if name.contains(['.', '[']) {
        return false;
    }
    let mut sizes = tree.items.windows(6).filter(|s| {
        s[0].text == "int"
            && s[1].text == "["
            && s[3].text == "]"
            && s[4].text == name
            && s[5].text == ";"
    });
    let Some(size) = sizes.next().and_then(|s| s[2].text.parse::<usize>().ok()) else {
        return false;
    };
    sizes.next().is_none()
        && (1..=64).contains(&size)
        && (0..size).all(|i| slots.contains(&format!("{name}[{i}]")))
}

// Count complete release statements once. Searching substrings would credit
// unrelated helpers, and a nested cursor such as a[ids[i]] must stay intact.
fn releases(tree: &Syntax<'_>) -> HashMap<String, usize> {
    let mut seen = HashMap::new();
    let ts = &tree.items;
    let word = |i: usize| ts.get(i).map_or("", |t| t.text);
    for prefix in ["UMSR47_Drop_", "PingDestroy"] {
        for call in tree.calls(prefix) {
            if call.spans.len() != 1 || word(call.after) != ";" {
                continue;
            }
            let start = call.index + 2;
            let field = if let Some(root) = call.name.strip_prefix("UMSR47_Drop_") {
                let index = ts[start..call.after - 1]
                    .iter()
                    .map(|t| t.text)
                    .collect::<String>();
                format!("{root}[{index}]")
            } else if call.name == "PingDestroy" && call.after + 1 < ts.len() {
                let (field, _, end) = path(tree, start);
                let (reset, _, eq) = path(tree, call.after + 1);
                if end != call.after - 1
                    || field != reset
                    || word(eq) != "="
                    || word(eq + 1) != "0"
                    || word(eq + 2) != ";"
                {
                    continue;
                }
                field
            } else {
                continue;
            };
            *seen.entry(field).or_default() += 1;
        }
    }
    seen
}

fn captured_field(field: &str) -> Option<String> {
    let tree = Syntax::parse(field).ok()?;
    let ts = &tree.items;
    let mut output = String::new();
    let mut cursor = 0;
    for call in tree.calls("Event") {
        if matches!(
            call.name,
            "EventPlayer" | "EventUnit" | "EventUnitTargetUnit"
        ) && call.after == call.index + 3
            && call.index > 0
            && ts[call.index - 1].text != "."
        {
            for t in &ts[cursor..call.index] {
                output.push_str(t.text);
            }
            output.push_str("uw");
            output.push_str(call.name);
            cursor = call.after;
        }
    }
    if cursor == 0 {
        return None;
    }
    for t in &ts[cursor..] {
        output.push_str(t.text);
    }
    Some(output)
}

fn drops_match(drops: &HashMap<String, usize>, seen: &HashMap<String, usize>) -> bool {
    let mut missing = HashMap::<String, usize>::new();
    for (field, count) in drops {
        let remain = count.saturating_sub(seen.get(field).copied().unwrap_or_default());
        if remain == 0 {
            continue;
        }
        let Some(captured) = captured_field(field) else {
            return false;
        };
        *missing.entry(captured).or_default() += remain;
    }
    missing.iter().all(|(field, count)| {
        seen.get(field).copied().unwrap_or_default()
            >= count + drops.get(field).copied().unwrap_or_default()
    })
}

fn history(clock: &Clock, field: &str, workers: &str, code: &str) -> bool {
    let stamp = key(field);
    clock.model.is_some()
        && [galaxy!("MarkerSeries50"), galaxy!("MarkerClock50")]
            .iter()
            .all(|template| workers.contains(&clock.format(template, field)))
        && [
            galaxy!("MarkerClockSave50"),
            galaxy!("MarkerClockRestore50"),
            galaxy!("MarkerSeriesIO50"),
            galaxy!("MarkerSeriesCheck50"),
        ]
        .iter()
        .all(|template| code.contains(&clock.format(template, field)))
        && workers.contains(&format!("UMSM50_Resolve{stamp}(uwMarkerSerial,{field})"))
        && code.contains(&format!("UMSM50_Valid{stamp}()"))
        && ["true", "false"]
            .iter()
            .all(|arg| code.contains(&format!("UMSM50_History{stamp}({arg})")))
}

fn persistent(code: &str, field: &str) -> bool {
    let token = key(field);
    code.contains(&format!("\"Persistent marker mismatch {token}\""))
        && ["true", "false"]
            .iter()
            .all(|arg| code.contains(&format!("UMS_PingState(\"{token}\",{field},{arg});")))
}

#[derive(Default)]
pub struct Inputs<'a> {
    pub original: &'a str,
    pub transformed: &'a str,
    pub repaint: &'a str,
    pub code: &'a str,
    pub excluded: Names,
    pub clocks: Clocks,
    pub workers: &'a str,
}

impl Inputs<'_> {
    pub fn classify(&self, markers: Names) -> Evidence {
        let mut out = Evidence::default();
        let actors = actor_slots(self.repaint);
        if actors.is_empty() && markers.is_empty() {
            return out;
        }
        let Ok(tree) = Syntax::parse(self.original) else {
            return out;
        };
        let final_code = crate::source::mask(self.transformed, crate::source::View::Declarations);
        for (family, f) in gather(&tree, actors, false) {
            if !f.uses.is_empty()
                && f.uses.is_subset(&f.slots)
                && f.uses
                    .iter()
                    .all(|s| final_code.contains(&format!("{s}=null;")))
            {
                out.owners.insert(
                    family,
                    "Observed actor templates and destruction. Animation phase is estimated."
                        .into(),
                );
            }
        }
        let families = gather(&tree, markers, true);
        let seen = if families.values().any(|f| !f.drops.is_empty()) {
            Syntax::parse(self.transformed)
                .map(|t| releases(&t))
                .unwrap_or_default()
        } else {
            HashMap::new()
        };
        for (family, f) in families {
            if f.uses.is_empty()
                || (!f.uses.is_subset(&f.slots) && !complete(&tree, &family, &f.slots))
                || !drops_match(&f.drops, &seen)
            {
                continue;
            }
            let independent = !self.excluded.contains(base(&family));
            let timed = f.slots.contains(&family)
                && self
                    .code
                    .contains(&format!("\"Timed marker mismatch {}\"", key(&family)));
            let message = if independent
                && complete(&tree, &family, &f.slots)
                && super::arrays::verified(&tree, base(&family), &f.slots, self)
            {
                out.verified.insert(family.clone());
                "Checked timed marker array. All publications, displaced generations, remaining game time, attachment and position readback."
            } else if timed {
                match self.clocks.get(&family) {
                    Some(clock)
                        if independent && history(clock, &family, self.workers, self.code) =>
                    {
                        out.verified.insert(family.clone());
                        "Checked marker generations. Active and displaced slots, remaining game time, worker identities and position readback."
                    }
                    Some(_) => "Timed marker properties checked. Earlier generations unverified",
                    None => "Timed marker properties checked. Remaining expiry clock unverified",
                }
            } else if independent && f.slots.iter().all(|field| persistent(self.code, field)) {
                out.verified.insert(family.clone());
                "Checked permanent marker with static model and scoped destruction"
            } else {
                "Persistent objective marker factories and tracked destruction"
            };
            out.owners.insert(family, message.into());
        }
        out
    }
}
