//! Capture point arguments in the actual game worker. An AST proof for the
//! original script alone is insufficient if lowering changed a registration.
use super::{
    observation::{EVENT, WRAPPED},
    Circle, Names,
};
use crate::{calls::Syntax, source::ScalarText, templates::render, tokens};
use std::collections::{BTreeMap, HashMap, HashSet};

const VISION: &str = "UMSR47_RegionCircle";
pub type Plans = BTreeMap<String, (String, Vec<Vec<String>>)>;
pub struct Inputs {
    pub plans: Plans,
    pub calls: HashSet<usize>,
    pub libraries: Vec<String>,
    pub private: Names,
    pub included: Names,
    pub reserved: Names,
}

pub type Changes = (String, Vec<(String, Circle)>);

pub fn eligible(source: &str, runtime: &str) -> bool {
    runtime.contains(EVENT)
        && runtime.contains("RegionCircle")
        && !["UMSC47_", "umsc47", "DataTableClear", "UMS.Circles."]
            .iter()
            .any(|key| source.contains(key))
}

fn site(row: &[String]) -> Option<String> {
    let [point, radius, enter] = row else {
        return None;
    };
    let text = tokens(point)
        .map(|t| t.map(|token| token.text))
        .collect::<Result<String, _>>()
        .ok()?;
    Some(format!("({text},{radius}),{enter}"))
}

fn wrapper(syntax: &Syntax<'_>, libs: &[String], first: usize) -> Option<usize> {
    let header = galaxy!("VisionOwners")
        .split_once("int UMSR47_Recipe(")?
        .0
        .trim();
    let mut owners = libs.iter().filter(|lib| lib.contains(header)).count();
    let mut offset = 0;
    for call in syntax.calls(VISION) {
        if call.name == VISION
            && call.index > 0
            && syntax.items[call.index - 1].text == "region"
            && syntax.items.get(call.after).is_some_and(|t| t.text == "{")
        {
            owners += 1;
            offset = syntax.items[syntax.closes[call.after]].end;
        }
    }
    (owners == 1 && offset <= first).then_some(offset)
}

impl Inputs {
    pub fn instrument(
        self,
        runtime: &str,
        mut owns: impl FnMut(&str, &str, &str) -> Result<bool, String>,
    ) -> Result<Option<Changes>, String> {
        let syntax = Syntax::parse(runtime)?;
        let ts = &syntax.items;
        let mut observed = HashMap::<&str, Vec<_>>::new();
        let mut denied = HashSet::new();
        let mut matched = 0;
        for call in syntax.calls("") {
            if !self.calls.contains(&call.start) {
                continue;
            }
            if !matches!(call.name, EVENT | WRAPPED) {
                return Ok(None);
            }
            matched += 1;
            let args = &ts[call.index + 2..call.after - 1];
            let Some(first) = args.first() else {
                continue;
            };
            let key = first.text;
            if !self.plans.contains_key(key) {
                continue;
            }
            if args.len() < 10
                || !matches!(args[4].text, "RegionCircle" | VISION)
                || [args[1].text, args[2].text, args[3].text] != [",", "null", ","]
            {
                denied.insert(key);
                continue;
            }
            observed.entry(key).or_default().push((
                &args[4],
                args[5..].iter().map(|t| t.text).collect::<String>(),
            ));
        }
        if matched != self.calls.len() {
            return Ok(None);
        }
        if runtime.contains("uwMap") {
            for w in ts.windows(3) {
                if w[0].text == "]" && w[1].text == "=" {
                    denied.insert(w[2].text);
                }
            }
        }
        let mut definitions = vec![];
        let mut patches = vec![];
        let mut plans = vec![];
        let mut vision = false;
        for (key, (callback, rows)) in self.plans {
            if denied.contains(key.as_str())
                || self.reserved.contains(&key)
                || matches!(
                    key.as_str(),
                    "phase" | "total" | "row" | "slot" | "i" | "n" | "same" | "fresh" | "shape"
                )
            {
                continue;
            }
            let Some(actual) = observed.remove(key.as_str()) else {
                continue;
            };
            if actual.len() != rows.len() {
                continue;
            }
            let constructor = actual[0].0.text;
            if actual.iter().any(|(t, _)| t.text != constructor) {
                continue;
            }
            // Workers may be emitted in a different order. Compare all
            // occurrences including duplicates, then log runtime order.
            let Some(mut wanted) = rows.iter().map(|row| site(row)).collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            wanted.sort_unstable();
            let mut found: Vec<_> = actual.iter().map(|(_, args)| args.as_str()).collect();
            found.sort_unstable();
            if found != wanted {
                continue;
            }
            if self.included.contains(&key) {
                if !self.private.contains(&key) || !self.private.contains(&callback) {
                    continue;
                }
                let mut sources = self
                    .libraries
                    .iter()
                    .filter(|s| s.contains(&key) && s.contains(&callback));
                let Some(src) = sources.next() else {
                    continue;
                };
                if sources.next().is_some() || !owns(src, &key, &callback)? {
                    continue;
                }
            }
            let idx = plans.len() + 1;
            definitions.push(render(
                galaxy!("CircleRecord"),
                &[
                    ("id", &idx.to_string()),
                    ("radius", &rows[0][1]),
                    ("constructor", constructor),
                ],
            ));
            plans.push((key, (idx, callback, constructor.to_string(), rows)));
            vision |= constructor == VISION;
            for (token, _) in actual {
                patches.push((token.start, token.end, idx));
            }
        }
        if patches.is_empty() {
            return Ok(None);
        }
        patches.sort_unstable();
        let mut at = 0;
        if vision {
            let Some(insert) = wrapper(&syntax, &self.libraries, patches[0].0) else {
                return Ok(None);
            };
            at = insert;
        }
        let view = ScalarText::new(runtime);
        let mut result = format!(
            "{}\n{}\n{}\n",
            view.slice(0, at),
            galaxy!("CircleCodec"),
            definitions.join("\n")
        );
        for (start, end, idx) in patches {
            if start < at {
                return Ok(None);
            }
            result.push_str(view.slice(at, start));
            result.push_str(&format!("UMSC47_Circle{idx}"));
            at = end;
        }
        result.push_str(&runtime[view.byte(at)..]);
        Ok(Some((result, plans)))
    }
}
