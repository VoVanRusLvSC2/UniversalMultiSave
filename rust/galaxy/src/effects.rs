//! Join Recovery's lexical owners to the original source and propagate suspension.
//! The caller supplies the library catalog for the current map and dependencies.
pub mod dependencies;
use crate::{calls::Syntax, Kind};
use std::collections::{HashMap, HashSet};

pub type Recovery = (Vec<Declaration>, Vec<OwnedCall>);
pub type Site = (String, usize);
pub type Declaration = (usize, String);
pub type OwnedCall = (usize, usize, String);
pub type Range = (usize, usize);

#[derive(Debug)]
pub struct Function {
    pub name: String,
    pub kind: String,
    pub arguments: Range,
    pub body: Range,
    pub line: usize,
    pub start: usize,
    pub calls: Vec<Site>,
    pub waits: Vec<Site>,
}

pub struct Effects {
    waits: HashSet<String>,
}

pub const NATIVE_WAITS: &str = include_str!("native_waits.txt");
pub const LIBRARY_WAITS: &str = include_str!("library_waits.txt");

impl Effects {
    pub fn catalog() -> Self {
        Self::new(
            NATIVE_WAITS
                .split_whitespace()
                .chain(LIBRARY_WAITS.split_whitespace())
                .map(String::from)
                .collect(),
        )
    }
    pub fn wait_names(&self) -> &HashSet<String> {
        &self.waits
    }

    pub fn new(names: Vec<String>) -> Self {
        Self {
            waits: names.into_iter().collect(),
        }
    }

    pub(crate) fn suspends(&self, syntax: &Syntax<'_>, i: usize) -> bool {
        let ts = &syntax.items;
        let name = ts[i].text;
        // Only a literal false, possibly parenthesized, proves non-blocking.
        // Transmission selection flags are distinct from WaitUntilDone.
        let (arity, flag) = match name {
            "TransmissionSendForPlayerSelect" => (13, 10),
            "TransmissionSendForPlayer" => (12, 10),
            "TriggerExecute" | "libNtve_gf_TriggerExecuteByName" => (3, 2),
            _ => {
                return self.waits.contains(name)
                    || name.starts_with("WaitFor")
                    || matches!(name, "TriggerExecuteWait" | "UMS_FilmCampaign")
            }
        };
        let end = syntax.closes[i + 1];
        let mut j = i + 2;
        let mut starts = vec![j];
        while j < end {
            if ts[j].text == "," {
                starts.push(j + 1);
            }
            j = syntax.closes[j].max(j) + 1;
        }
        if starts.len() != arity {
            return true;
        }
        let mut begin = starts[flag];
        let mut stop = starts.get(flag + 1).map_or(end, |n| n - 1);
        while begin < stop && ts[begin].text == "(" && syntax.closes[begin] == stop - 1 {
            begin += 1;
            stop -= 1;
        }
        stop != begin + 1 || ts[begin].text != "false"
    }

    pub fn wait_calls(&self, source: &str) -> Result<Vec<Site>, String> {
        let syntax = Syntax::parse(source)?;
        Ok(syntax
            .items
            .windows(2)
            .enumerate()
            .filter(|(i, w)| {
                w[0].kind == Kind::Name && w[1].text == "(" && self.suspends(&syntax, *i)
            })
            .map(|(_, w)| (w[0].text.into(), w[0].line))
            .collect())
    }

    pub fn functions(
        &self,
        source: &str,
        recovery: Option<Recovery>,
    ) -> Result<Vec<Function>, String> {
        let syntax = Syntax::parse(source)?;
        let ts = &syntax.items;
        let Some((declarations, calls)) = recovery else {
            return self.fragments(&syntax);
        };
        let offsets: HashMap<_, _> = ts.iter().enumerate().map(|(i, t)| (t.start, i)).collect();
        let token = |pos| {
            offsets
                .get(&pos)
                .copied()
                .ok_or_else(|| format!("Recovery offset mismatch at {pos}"))
        };
        let mut functions = Vec::with_capacity(declarations.len());
        for (pos, name) in declarations {
            let i = token(pos)?;
            if ts[i].text != name {
                return Err(format!(
                    "Recovery declaration mismatch at {name}, line {}",
                    ts[i].line
                ));
            }
            functions.push(declaration(&syntax, i)?);
        }
        for (pos, owner, name) in calls {
            let i = token(pos)?;
            let f = functions
                .get_mut(owner)
                .ok_or_else(|| format!("Missing Recovery owner for {name}"))?;
            if ts.get(i + 1).map(|t| t.text) != Some("(") || pos < f.body.0 || pos >= f.body.1 {
                return Err(format!(
                    "Recovery call mismatch at {name}, line {}",
                    ts[i].line
                ));
            }
            self.add_site(&syntax, f, i, name);
        }
        // Every declaration must be backed by an actual pair of braces.
        debug_assert!(functions.iter().all(|f| f.body.0 <= f.body.1));
        Ok(functions)
    }

    fn add_site(&self, syntax: &Syntax<'_>, f: &mut Function, i: usize, name: String) {
        let site = (name, syntax.items[i].line);
        if self.suspends(syntax, i) {
            f.waits.push(site.clone());
        }
        f.calls.push(site);
    }

    /// Extended syntax can produce Recovery diagnostics. Keep the token-based
    /// fragment route explicit so it cannot hide invalid owner information.
    pub fn fragments(&self, syntax: &Syntax<'_>) -> Result<Vec<Function>, String> {
        let ts = &syntax.items;
        let links = &syntax.closes;
        let mut i = 0;
        let mut found = Vec::new();
        while i < ts.len() {
            if ts[i].text != "{" {
                i += 1;
                continue;
            }
            let end = links[i];
            if i >= 4 && ts[i - 1].text == ")" {
                let opening = links[i - 1];
                if opening >= 2 && ts[opening - 1].kind == Kind::Name {
                    let mut f = declaration(syntax, opening - 1)?;
                    for j in i + 1..end - 1 {
                        if ts[j].kind == Kind::Name
                            && ts[j + 1].text == "("
                            && !matches!(ts[j].text, "if" | "for" | "while" | "switch")
                        {
                            self.add_site(syntax, &mut f, j, ts[j].text.into());
                        }
                    }
                    found.push(f);
                }
            }
            i = end + 1;
        }
        Ok(found)
    }
}

fn declaration(syntax: &Syntax<'_>, i: usize) -> Result<Function, String> {
    let ts = &syntax.items;
    let error = || {
        format!(
            "Recovery declaration mismatch at {}, line {}",
            ts[i].text, ts[i].line
        )
    };
    if i == 0 || ts.get(i + 1).map(|t| t.text) != Some("(") {
        return Err(error());
    }
    let close = syntax.closes[i + 1];
    let begin = close + 1;
    if ts.get(begin).map(|t| t.text) != Some("{") {
        return Err(error());
    }
    let end = syntax.closes[begin];
    Ok(Function {
        name: ts[i].text.into(),
        kind: ts[i - 1].text.into(),
        arguments: (ts[i + 1].end, ts[close].start),
        body: (ts[begin].end, ts[end].start),
        line: ts[i].line,
        start: ts[i - 1].start,
        calls: vec![],
        waits: vec![],
    })
}

pub type Summary = (String, Vec<String>, bool);

/// Reverse reachability handles mutual recursion and repeated declarations.
pub fn suspending(definitions: &[Summary]) -> HashSet<String> {
    let mut parents: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut live = HashSet::new();
    let mut pending = Vec::new();
    for (name, calls, waits) in definitions {
        for call in calls {
            parents.entry(call).or_default().push(name);
        }
        if *waits && live.insert(name.as_str()) {
            pending.push(name.as_str());
        }
    }
    while let Some(child) = pending.pop() {
        for &parent in parents.get(child).into_iter().flatten() {
            if live.insert(parent) {
                pending.push(parent);
            }
        }
    }
    live.into_iter().map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_constant_flags_can_skip() {
        let effects = Effects::new(vec!["LibraryWait".into()]);
        let s =
            "TriggerExecute(f(1,2),true,((false))); TriggerExecute(x,false,flag);\nLibraryWait();";
        assert_eq!(
            effects.wait_calls(s).unwrap(),
            [("TriggerExecute".into(), 1), ("LibraryWait".into(), 2)]
        );
        let s = "TransmissionSendForPlayerSelect(a,b,c,d,e,f,g,h,i,j,false,k,true)";
        assert!(effects.wait_calls(s).unwrap().is_empty());
    }
    #[test]
    fn recovery_and_fragments() {
        let effects = Effects::new(vec!["Wait".into()]);
        let code = "void F(){ Wait(1,0); }";
        let declarations = vec![(5, "F".into())];
        let calls = vec![(10, 0, "Wait".into())];
        let f = effects
            .functions(code, Some((declarations.clone(), calls)))
            .unwrap();
        assert_eq!(f[0].waits, effects.functions(code, None).unwrap()[0].waits);
        assert!(effects
            .functions(code, Some((declarations, vec![(10, 1, "Wait".into())])))
            .is_err());
    }
    #[test]
    fn reverse_closure() {
        let graph = vec![
            ("A".into(), vec!["B".into()], false),
            ("B".into(), vec!["A".into()], true),
            ("C".into(), vec!["C".into()], false),
        ];
        assert_eq!(suspending(&graph), HashSet::from(["A".into(), "B".into()]));
    }
}
