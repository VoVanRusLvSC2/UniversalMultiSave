//! Eligibility for a single unit crossing. Only accept the generated pure
//! condition block and an exact finite union of unit type comparisons. A
//! condition check is not an action dispatch. Never reorder registrations
//! or call a listener to "test" it during restoration.
use crate::packed::{delimiters, tokens, Words};
use std::collections::{BTreeMap, BTreeSet};

type Types = BTreeSet<String>;
#[derive(Default)]
pub struct Filters(BTreeMap<String, Types>);

fn identifier(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric())
}

fn alternatives(
    w: Words,
    pairs: &[usize],
    mut i: usize,
    end: usize,
    out: &mut Types,
    depth: usize,
) -> Option<()> {
    if depth > 64 || i >= end {
        return None;
    }
    loop {
        if w[i] == "(" {
            let close = pairs[i];
            if close <= i || close >= end {
                return None;
            }
            alternatives(w, pairs, i + 1, close, out, depth + 1)?;
            i = close + 1;
        } else {
            let ["UnitGetType", "(", "EventUnit", "(", ")", ")", "==", value] = w.get(i..i + 8)?
            else {
                return None;
            };
            let id = value.strip_prefix('"')?.strip_suffix('"')?;
            if !identifier(id) {
                return None;
            }
            // Conservative across engines that fold catalog ID case.
            out.insert(id.to_ascii_lowercase());
            i += 8;
        }
        if i == end {
            return Some(());
        }
        if i >= end || w[i] != "||" || i + 1 >= end {
            return None;
        }
        i += 1;
    }
}

fn protected(
    w: Words,
    pairs: &[usize],
    mut start: usize,
    end: usize,
    test: &str,
    run: &str,
) -> Option<(Types, usize)> {
    // Declarations without initializers are hoisted by the frame compiler.
    while let Some(["int" | "fixed" | "bool", name, ";"]) = w.get(start..start + 3) {
        if !identifier(name) || *name == test || *name == run {
            return None;
        }
        start += 3;
    }
    if w.get(start..start + 8)? != ["if", "(", test, ")", "{", "if", "(", "!"] {
        return None;
    }
    let close = pairs[start + 6];
    let mut types = Types::new();
    alternatives(w, pairs, start + 8, close, &mut types, 0)?;
    let actions = close + 17;
    if actions >= end
        || w.get(close..actions)?
            != [
                ")", "{", "return", "false", ";", "}", "}", "if", "(", "!", run, ")", "{",
                "return", "true", ";", "}",
            ]
    {
        return None;
    }
    Some((types, actions))
}

fn safe_receiver(f: &str) -> bool {
    matches!(
        f,
        "UnitGetPosition"
            | "UnitGetType"
            | "UnitGetCustomValue"
            | "UnitSetCustomValue"
            | "UnitHasBehavior2"
            | "UnitBehaviorEffectPlayer"
            | "UnitSetHeight"
            | "UMSX_UnitSetHeight"
            | "libNtve_gf_MainActorofUnit"
            | "UnitKill"
            | "UnitRemove"
    )
}

fn safe_actions(w: Words, framed: bool) -> bool {
    let mut captures = 0;
    for (i, t) in w.iter().enumerate() {
        if *t == "EventUnit" {
            if w.get(i + 1..i + 3) != Some(&["(", ")"][..]) {
                return false;
            }
            if framed {
                if i < 2 || w[i - 2..i] != ["uwEventUnit", "="] {
                    return false;
                }
                captures += 1;
            } else if i < 2 || w[i - 1] != "(" || !safe_receiver(w[i - 2]) {
                return false;
            }
        }
        if framed && *t == "uwEventUnit" {
            if i >= 1 && w[i - 1] == "unit" && w.get(i + 1) == Some(&";") {
                continue;
            }
            if w.get(i + 1..i + 3) == Some(&["=", "EventUnit"][..]) {
                continue;
            }
            if matches!(w.get(i+1..i+6),Some(["=",data,"[","uwSlot","]"]) if data.starts_with("uwDataunit"))
            {
                continue;
            }
            // The slot number is assigned by the compiler, not the map.
            if i >= 5
                && w[i - 5].starts_with("uwDataunit")
                && w[i - 4..i] == ["[", "uwSlot", "]", "="]
            {
                continue;
            }
            if i < 2 || w[i - 1] != "(" || !safe_receiver(w[i - 2]) {
                return false;
            }
        }
    }
    !framed || captures == 1
}

impl Filters {
    /// Compare the authored condition with the worker's actual entry point.
    /// On packed verification the condition is checked against the manifest.
    pub fn inspect<'a>(
        callbacks: impl Iterator<Item = (&'a str, &'a str)>,
        sources: impl Iterator<Item = &'a str>,
        authored: bool,
    ) -> Self {
        let callbacks = callbacks.collect::<BTreeMap<_, _>>();
        if callbacks.is_empty() {
            return Self::default();
        }
        let mut proofs = BTreeMap::new();
        let mut worker_bodies = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for src in sources {
            // A transfer can only use unit type as its discriminator when
            // no script in the closure changes the type in place. Check
            // includes as well as the bodies selected below.
            let changes = [
                "UnitSetType",
                "UnitMorph",
                "UnitChangeType",
                "UnitTransform",
                "UnitReplace",
                "ReplaceUnit",
                "UnitRevive",
            ];
            if !src.contains("UMSW_Run")
                && !callbacks.keys().any(|name| src.contains(*name))
                && !changes.iter().any(|id| src.contains(id))
            {
                continue;
            }
            let Ok(w) = tokens(src.trim_start_matches('\u{feff}')) else {
                return Self::default();
            };
            if w.windows(2)
                .any(|p| p[1] == "(" && changes.iter().any(|id| p[0].contains(id)))
            {
                return Self::default();
            }
            let Ok(pairs) = delimiters(&w) else {
                return Self::default();
            };
            for (i, word) in w.iter().enumerate() {
                if *word != "bool" {
                    continue;
                }
                let Some(&name) = w.get(i + 1) else {
                    continue;
                };
                if !authored
                    && name.starts_with("UMSW_Run")
                    && w.get(i + 2..i + 5) == Some(&["(", ")", "{"][..])
                {
                    let body = &w[i + 5..pairs[i + 4]];
                    let mut owners = body
                        .windows(8)
                        .filter(|s| {
                            s[..4] == ["uwParent", "=", "UMSW_Parent", "("]
                                && s[5..] == [",", "uwSlot", ")"]
                        })
                        .map(|s| s[4]);
                    let owner = owners.next();
                    if owners.next().is_some() {
                        return Self::default();
                    }
                    if let Some(owner) = owner {
                        if !callbacks.values().any(|v| *v == owner) {
                            continue;
                        }
                        let val = safe_actions(body, true).then_some(owner);
                        if worker_bodies.insert(name, val).is_some() {
                            return Self::default();
                        }
                    }
                    continue;
                }
                let Some(&field) = callbacks.get(name) else {
                    continue;
                };
                let Some(["(", "bool", test, ",", "bool", run, ")", "{"]) = w.get(i + 2..i + 10)
                else {
                    continue;
                };
                if !seen.insert(name) || test == run {
                    return Self::default();
                }
                let end = pairs[i + 9];
                let Some((types, actions)) = protected(&w, &pairs, i + 10, end, test, run) else {
                    continue;
                };
                let body = &w[actions..end];
                let worker = if authored {
                    if !safe_actions(body, false) {
                        continue;
                    }
                    None
                } else {
                    // A suspended action may discard the worker result. In
                    // either form the entire condition gate ran before the
                    // sole dispatch. Check its owner and capture below.
                    match body {
                        ["return", function, "(", ")", ";"]
                        | [function, "(", ")", ";", "return", "true", ";"] => Some(*function),
                        _ => continue,
                    }
                };
                proofs.insert(name, (field, types, worker));
            }
        }
        Self(
            proofs
                .into_iter()
                .filter_map(|(name, (field, types, worker))| {
                    if let Some(worker) = worker {
                        if worker_bodies.get(worker) != Some(&Some(field)) {
                            return None;
                        }
                    }
                    Some((name.to_owned(), types))
                })
                .collect(),
        )
    }

    pub fn retain_matching(&mut self, authored: &Self) {
        self.0
            .retain(|name, values| authored.0.get(name) == Some(values));
    }

    pub(super) fn partition<'a>(&self, callbacks: impl Iterator<Item = &'a str>) -> Option<String> {
        let mut union = BTreeSet::new();
        let mut details = vec![];
        for name in callbacks {
            let types = self.0.get(name)?;
            if types.is_empty() || types.iter().any(|value| !union.insert(value)) {
                return None;
            }
            details.push(format!(
                "{name}={}",
                types.iter().cloned().collect::<Vec<_>>().join("|")
            ));
        }
        Some(details.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = r#"bool First(bool c,bool a) {
        int scratch;
        if(c) {if(!((UnitGetType(EventUnit())=="One") || UnitGetType(EventUnit())=="Two")) {return false;}}
        if(!a) {return true;}
        UnitKill(EventUnit());return true;
    }"#;
    const B: &str = r#"bool Second(bool c,bool a) {
        if(c) {if(!(UnitGetType(EventUnit())=="Three")) {return false;}}
        if(!a) {return true;}
        UnitRemove(EventUnit());return true;
    }"#;
    fn authored(x: &str, y: &str) -> Filters {
        Filters::inspect(
            [("First", "a"), ("Second", "b")].into_iter(),
            [x, y].into_iter(),
            true,
        )
    }

    #[test]
    fn disjoint_exact_filters_only() {
        let proof = |p: Filters| p.partition(["First", "Second"].into_iter());
        assert!(proof(authored(A, B)).is_some());
        for unsafe_entry in [
            B.replace("Three", "tWo"),
            B.replace("Three", ""),
            B.replace("==", "!="),
            B.replace("if(c)", "if(false)"),
            B.replace("if(c)", "Publish();if(c)"),
            B.replace("UnitRemove", "Escape"),
            B.replace("UnitRemove", "UnitSetType"),
            B.replace("return false", "return true"),
            B.replace("UnitGetType(EventUnit())", "UnitGetType(OtherUnit())"),
            B.replace("==\"Three\"", "==\"Three\"||true"),
            B.replace("==\"Three\"", "==\"Three\"||"),
            B.to_owned() + B,
        ] {
            assert!(
                proof(authored(A, &unsafe_entry)).is_none(),
                "{unsafe_entry}"
            );
        }
        assert!(authored(A, B)
            .partition(["First", "First"].into_iter())
            .is_none());
    }

    #[test]
    fn lowered_guard_and_worker_must_agree() {
        let source = A.replace("UnitKill(EventUnit());return true;", "return UMSW_Run17();");
        let worker="bool UMSW_Run17(){unit uwEventUnit; uwParent=UMSW_Parent(a,uwSlot); uwEventUnit=EventUnit();UnitKill(uwEventUnit);return true;}";
        let check = |entry: &str, body: &str| {
            let mut proof = Filters::inspect(
                [("First", "a")].into_iter(),
                [entry, body].into_iter(),
                false,
            );
            proof.retain_matching(&authored(A, B));
            !proof.0.is_empty()
        };
        assert!(check(&source, worker));
        let discard = source.replace("return UMSW_Run17();", "UMSW_Run17();return true;");
        assert!(check(&discard, worker));
        for action in [
            "UMSW_Run17();return false;",
            "UMSW_Run17();UMSW_Run17();return true;",
            "UMSW_Run17();Publish();return true;",
            "UMSW_Run18();return true;",
            "UMSW_Run17(EventUnit());return true;",
        ] {
            assert!(
                !check(&source.replace("return UMSW_Run17();", action), worker),
                "{action}"
            );
        }
        assert!(!check(&discard, &worker.replace("Parent(a", "Parent(b")));
        assert!(!check(&discard, &worker.replace("UnitKill", "Leak")));
        assert!(!check(&discard.replace("One", "Three"), worker));
        assert!(!check(&source.replace("One", "Two"), worker));
        assert!(!check(&source, &worker.replace("Parent(a", "Parent(b")));
        assert!(!check(&source, &worker.replace("UnitKill", "Leak")));
        assert!(!check(&source, ""));
    }
}
