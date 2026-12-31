//! Prove event comparisons made inside synchronous action helpers. Recovery
//! supplies the affected fields and readers. Reconstruct the call edges again
//! from the linked program because lowering can move the action into a worker.
use crate::{
    packed::{delimiters, tokens, Words},
    transfer::{
        projection::{routes, Graph, Sites},
        registry::layout::declaration,
        Routes,
    },
};
use std::collections::{BTreeMap, BTreeSet};

const TAG: &str = "HelperClick74";

struct Receipt<'a> {
    owner: &'a str,
    callback: &'a str,
    line: String,
}

struct Program<'a> {
    w: Words<'a>,
    pairs: Vec<usize>,
    bodies: BTreeMap<usize, (&'a str, usize)>,
}

impl<'a> Program<'a> {
    fn parse(w: Words<'a>) -> Result<Self, String> {
        let pairs = delimiters(w)?;
        let mut bodies = BTreeMap::new();
        for (i, p) in w.windows(3).enumerate() {
            if matches!(p[0], "bool" | "void") && p[2] == "(" {
                let start = pairs[i + 2] + 1;
                if w.get(start) == Some(&"{") {
                    bodies.insert(start, (p[1], pairs[start]));
                }
            }
        }
        Ok(Self { w, pairs, bodies })
    }

    // Reject references as values, string dispatch, extra callers, or calls
    // inside expressions. A prototype is not an invocation.
    fn caller(&self, name: &str, ty: &str) -> Option<Option<&'a str>> {
        let quoted = format!("\"{name}\"");
        let mut caller = None;
        let mut defined = false;
        for (i, &word) in self.w.iter().enumerate() {
            if word == quoted {
                return None;
            }
            if word != name {
                continue;
            }
            if i == 0 || self.w.get(i + 1) != Some(&"(") {
                return None;
            }
            if self.w[i - 1] == ty {
                match *self.w.get(self.pairs[i + 1] + 1)? {
                    ";" => continue,
                    "{" if !defined => {
                        defined = true;
                        continue;
                    }
                    _ => return None,
                }
            }
            if self.w.get(i + 1..i + 4) != Some(&["(", ")", ";"][..])
                || !matches!(self.w[i - 1], ";" | "{" | "}")
            {
                return None;
            }
            let (_, &(parent, end)) = self.bodies.range(..i).next_back()?;
            if i >= end || caller.replace(parent).is_some() {
                return None;
            }
        }
        defined.then_some(caller)
    }

    fn listener(&self, callback: &str) -> Option<&'a str> {
        let quoted = format!("\"{callback}\"");
        let mut owners = self
            .w
            .windows(7)
            .filter(|p| p[1..] == ["=", "TriggerCreate", "(", &quoted, ")", ";"]);
        let owner = owners.next()?[0];
        if owners.next().is_some()
            || self.bodies.values().filter(|(f, _)| *f == callback).count() != 1
        {
            return None;
        }
        let mut calls = self.w.windows(3).enumerate().filter(|(_, p)| {
            matches!(
                p[0],
                "UMSX_TriggerAddEventDialogControl" | "TriggerAddEventDialogControl"
            ) && p[1] == "("
                && p[2] == owner
        });
        let (i, _) = calls.next()?;
        (calls.next().is_none()
            && self.w[i + 2..self.pairs[i + 1]]
                == [
                    owner,
                    ",",
                    "c_playerAny",
                    ",",
                    "c_invalidDialogControlId",
                    ",",
                    "c_triggerControlEventTypeClick",
                ])
        .then_some(owner)
    }

    fn receipt(&self, path: &str, name: &str) -> Option<Receipt<'a>> {
        let mut bodies = self.bodies.iter().filter(|(_, (f, _))| *f == name);
        let (&start, &(_, end)) = bodies.next()?;
        if bodies.next().is_some() {
            return None;
        }
        // Each edge must be a single direct, synchronous call. The compiler
        // may insert an immediate action worker between the entry and the
        // first action. A resumable worker needs a separate event-frame proof.
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut parent = self.caller(name, "void")?;
        let (owner, callback) = loop {
            let Some(f) = parent else {
                if !chain.is_empty() {
                    return None;
                }
                break ("-", "-");
            };
            if !visited.insert(f) {
                return None;
            }
            if let Some(owner) = self.listener(f) {
                break (owner, f);
            }
            if super::dispatch::worker(f) {
                if !f.starts_with("UMSX_Action") {
                    return None;
                }
                parent = self.caller(f, "bool")?;
            } else {
                chain.push(f);
                parent = self.caller(f, "void")?;
            }
        };
        let mut targets = vec![];
        let pattern = tokens(path).ok()?;
        let leaf = path.rsplit('.').next()?.split('[').next()?;
        if pattern.is_empty() || leaf.is_empty() {
            return None;
        }
        let body = &self.w[start + 1..end];
        for (at, cell) in body.windows(pattern.len()).enumerate() {
            if cell[0] != pattern[0] || super::indexed_path(&cell.concat()) != path {
                continue;
            }
            let end = at + cell.len();
            let right = body.get(end..end + 4) == Some(&["==", "EventDialogControl", "(", ")"][..])
                && at > 0
                && body[at - 1] == "(";
            let left = at >= 4
                && body[at - 4..at] == ["EventDialogControl", "(", ")", "=="]
                && body.get(end) == Some(&")");
            if left == right {
                return None;
            }
            targets.push(format!("{}{}", if left { "L" } else { "R" }, cell.concat()));
        }
        // A computed subscript can occupy more tokens than the declared
        // shape. Never certify a subset just because another cell matched.
        if targets.is_empty() || body.iter().filter(|&&w| w == leaf).count() != targets.len() {
            return None;
        }
        let via = if chain.is_empty() {
            "-".into()
        } else {
            chain.join(",")
        };
        let line = format!(
            "{TAG}\tControl\t{path}\t{owner}\t{name}\t{callback}\t{}\t{via}",
            targets.join(",")
        );
        Some(Receipt {
            owner,
            callback,
            line,
        })
    }
}

/// Close a group only if every reader missing from the ordinary event graph
/// has a proof, and at least one of those readers belongs to a startup click.
pub fn collect(
    source: &str,
    sites: &Sites,
    graph: &Graph,
    fixed: &Routes,
    report: &[String],
) -> Vec<String> {
    let known = routes(report, false);
    let mut groups = BTreeMap::new();
    for (path, _, _) in &graph.edges {
        if graph.native.get(path).map(String::as_str) != Some("c_triggerControlTypeButton") {
            continue;
        }
        let shape = declaration(path);
        for (_, fact) in sites.effects.iter().filter(|(s, _)| *s == shape) {
            for f in &fact.events {
                if !known.contains(&(path.clone(), f.clone())) && !fixed.values().any(|v| v == f) {
                    groups.entry(path).or_insert_with(BTreeSet::new).insert(f);
                }
            }
        }
    }
    if groups.is_empty() {
        return vec![];
    }
    let Ok(words) = tokens(source.trim_start_matches('\u{feff}')) else {
        return vec![];
    };
    let Ok(program) = Program::parse(&words) else {
        return vec![];
    };
    let mut out = vec![];
    for (path, functions) in groups {
        let Some(rows) = functions
            .into_iter()
            .map(|f| program.receipt(path, f))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let mut active = rows.iter().filter(|r| r.owner != "-").peekable();
        if active.peek().is_some()
            && active.all(|r| fixed.get(r.owner).is_some_and(|f| f == r.callback))
        {
            out.extend(rows.into_iter().map(|r| r.line));
        }
    }
    out
}

pub fn verify<'a>(
    main: &[&'a str],
    rows: &[String],
    includes: impl Iterator<Item = &'a str>,
) -> Result<(), String> {
    let mut entries = rows
        .iter()
        .filter(|r| r.split('\t').next() == Some(TAG))
        .peekable();
    if entries.peek().is_none() {
        return Ok(());
    }
    let mut words = main.to_vec();
    for file in includes {
        words.extend(tokens(file.trim_start_matches('\u{feff}'))?);
    }
    let program = Program::parse(&words)?;
    let mut seen = BTreeSet::new();
    let mut active = BTreeSet::new();
    for entry in entries {
        let cols = entry.split('\t').collect::<Vec<_>>();
        let [_, "Control", path, owner, name, _, _, _] = cols.as_slice() else {
            return Err("Invalid helper click receipt".into());
        };
        if !seen.insert((*path, *name))
            || program.receipt(path, name).is_none_or(|r| r.line != *entry)
        {
            return Err(format!("Changed click dispatch for {path} in {name}"));
        }
        if *owner != "-" {
            active.insert(*path);
        }
    }
    if seen.iter().any(|(path, _)| !active.contains(path)) {
        return Err("Missing live helper click".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::projection::{self, Effects};

    const SOURCE: &str = r#"
        void Buy();
        void Unused(int index){ if((store.keys[index]==EventDialogControl())){} }
        void Buy(){
           if((store.keys[2]==EventDialogControl())){Take(2);}
           if((store.keys[7]==EventDialogControl())){Take(7);}
        }
        bool Entry(bool c, bool run) { if(!run){return true;} Buy(); return true;}
        void Init(){
           hook=TriggerCreate("Entry");
           TriggerAddEventDialogControl(hook,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
        }
    "#;
    const FIELD: &str = "store.keys[i0]";
    fn fixture() -> (Sites, Graph, Routes) {
        let s = Sites {
            effects: vec![(
                "store.keys[]".into(),
                Effects {
                    makers: vec!["libNtve_gf_CreateDialogItemButton".into()],
                    writes: vec![
                        "DialogControlFadeTransparency".into(),
                        "libNtve_gf_SetDialogItemTooltip".into(),
                    ],
                    events: vec!["Buy".into(), "Unused".into()],
                    ..Default::default()
                },
            )],
            ..Default::default()
        };
        let g = Graph {
            edges: vec![(FIELD.into(), "panel".into(), "panel".into())],
            native: Routes::from([(FIELD.into(), "c_triggerControlTypeButton".into())]),
            ..Default::default()
        };
        (s, g, Routes::from([("hook".into(), "Entry".into())]))
    }
    fn gather(src: &str) -> Vec<String> {
        let (s, g, fixed) = fixture();
        collect(src, &s, &g, &fixed, &[])
    }

    #[test]
    fn click_proof_survives_immediate_action_lowering() {
        let notes = gather(SOURCE);
        assert_eq!(notes.len(), 2);
        let (s, g, _) = fixture();
        let check = |rows: &[String]| {
            projection::plan_fields(&s, &g, rows, [(0, FIELD)])
                .unwrap()
                .profiles
                .contains(FIELD)
        };
        assert!(!check(&[]));
        assert!(check(&notes));
        assert!(!check(&notes[..1]));
        let packed = SOURCE
            .replace(" Buy(); return true;", " UMSX_Action28(); return true;")
            .replace("TriggerAddEvent", "UMSX_TriggerAddEvent")
            + "bool UMSX_Action28(){Buy();return true;}";
        let inspect = |src: &str| verify(&tokens(src).unwrap(), &notes, std::iter::empty());
        inspect(&packed).unwrap();
        for (from, to) in [
            ("UMSX_Action28", "UMSW_Run28"),
            ("keys[7]", "keys[1]"),
            ("Buy();return", "return"),
            ("EventDialogControl", "EventPlayer"),
            ("EventTypeClick", "EventTypeChecked"),
            ("hook,c_playerAny", "other,c_playerAny"),
        ] {
            assert!(inspect(&packed.replace(from, to)).is_err(), "{from}");
        }
        for file in [
            "void Second(){Buy();}",
            "void Second(){Unused(9);}",
            "void Alias(){a=Buy;}",
        ] {
            assert!(verify(&tokens(&packed).unwrap(), &notes, [file].into_iter()).is_err());
        }
    }

    #[test]
    fn nested_and_reverse_readers_require_the_whole_call_chain() {
        let src = SOURCE
            .replace(
                "store.keys[2]==EventDialogControl()",
                "EventDialogControl()==store.keys[2]",
            )
            .replace(" Buy(); return true;", " Route(); return true;")
            + "void Route(){Buy();}";
        let notes = gather(&src);
        assert_eq!(notes.len(), 2);
        verify(&tokens(&src).unwrap(), &notes, std::iter::empty()).unwrap();
        let bypass = src.replace("Route", "Shortcut");
        assert!(verify(&tokens(&bypass).unwrap(), &notes, std::iter::empty()).is_err());
        assert!(gather(&src.replace("keys[7]", "keys[k+1]")).is_empty());
        assert!(gather(&src.replace("Route(); return", "Route(); Route(); return")).is_empty());
    }
    #[test]
    fn reject_ambiguous_or_unowned_click_actions() {
        for extra in [
            "void Copy(){Buy();}",
            "void Copy(){x=Unused;}",
            "void Copy(){x=\"Unused\";}",
            "void Init2(){other=TriggerCreate(\"Entry\");}",
            "void Init2(){TriggerAddEventDialogControl(hook,1,k,t);}",
        ] {
            assert!(gather(&format!("{SOURCE}{extra}")).is_empty(), "{extra}");
        }
        assert!(gather(&SOURCE.replace(" Buy(); return true;", " return true;")).is_empty());
    }
}
