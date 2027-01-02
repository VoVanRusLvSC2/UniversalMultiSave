//! Addressable player windows have sparse, independent slots. Check both the
//! original publications and their wrapped copies in the delivered script.
use super::handles::{ident, once};
use crate::{
    keys::binding_key,
    packed::{delimiters, positions, tokens, Words},
};
use std::collections::BTreeSet;
pub mod rows;
pub mod stream;

const TAG: &str = "SeatWindows66\tDialog\t";
const VERDICT: &str = "Ordered stock roster. Active player slots.";

#[derive(Debug)]
pub struct Family {
    pub parent: String,
    pub axis: String,
    pub group: String,
    pub width: usize,
    pub children: Vec<(String, String)>,
}

fn array(path: &str) -> bool {
    path.strip_suffix("[i0]").is_some_and(ident)
}

impl Family {
    pub fn receipt(&self) -> String {
        let members = self
            .children
            .iter()
            .map(|(p, kind)| format!("{kind}:{p}"))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{TAG}{}\t{}\t{}\t{}\t{members}",
            self.parent, self.axis, self.group, self.width
        )
    }

    fn key(&self) -> String {
        binding_key(&self.parent, "Dialog")
    }

    pub fn marker(&self) -> String {
        let old = self.parent.replace("i0]", &format!("{}]", self.axis));
        let visible = (0..self.width)
            .map(|p| format!("({p}<c_maxPlayers && DialogIsVisible({old},{p}))"))
            .collect::<Vec<_>>()
            .join(" || ");
        galaxy!("SeatPublication66")
            .replace("@previous", &old)
            .replace("@visible", &visible)
            .replace("@key", &format!("\"{}\"", self.key()))
    }

    pub fn guard(&self) -> String {
        format!(
            r#"if (DataTableGetBool(true,"UMS.unowned."+"{}")) {{ return false; }}"#,
            self.key()
        )
    }

    // Only direct reads with a known receiver may escape the constructor.
    // In particular a saved numeric alias would point to a different button
    // after a cold load. EventDialogControl is compared to the new ID instead.
    fn private(&self, w: Words, pairs: &[usize]) -> Option<()> {
        for path in std::iter::once(&self.parent).chain(self.children.iter().map(|v| &v.0)) {
            let name = path.strip_suffix("[i0]")?;
            let parent = path == &self.parent;
            let mut declarations = 0;
            let mut publications = 0;
            for (i, _) in w.iter().enumerate().filter(|(_, t)| **t == name) {
                if i >= 4
                    && w[i - 4..i] == ["int", "[", self.width.to_string().as_str(), "]"]
                    && *w.get(i + 1)? == ";"
                {
                    declarations += 1;
                    continue;
                }
                if *w.get(i + 1)? != "[" {
                    return None;
                }
                let end = pairs[i + 1] + 1;
                if *w.get(end)? == "=" {
                    let rhs = if parent {
                        "DialogLastCreated"
                    } else {
                        "DialogControlLastCreated"
                    };
                    let invalid = if parent {
                        "c_invalidDialogId"
                    } else {
                        "c_invalidDialogControlId"
                    };
                    if w.get(end + 1..end + 3)? == [invalid, ";"] {
                        continue;
                    }
                    if w.get(end + 1..end + 5)? != [rhs, "(", ")", ";"] {
                        return None;
                    }
                    publications += 1;
                } else if parent {
                    if i < 2
                        || !matches!(
                            w[i - 2],
                            "DialogSetVisible" | "DialogIsVisible" | "DialogSetPosition"
                        )
                        || w[i - 1] != "("
                        || *w.get(end)? != ","
                    {
                        return None;
                    }
                } else if i < 4
                    || w[i - 4..i] != ["EventDialogControl", "(", ")", "=="]
                    || *w.get(end)? != ")"
                {
                    return None;
                }
            }
            if declarations != 1 || publications != 1 {
                return None;
            }
        }
        Some(())
    }

    pub fn publication(&self, w: Words, wrapped: bool, marked: bool) -> Option<usize> {
        if !(17..=64).contains(&self.width)
            || !array(&self.parent)
            || !ident(&self.group)
            || !ident(&self.axis)
            || self.axis == self.group
            || self.children.is_empty()
            || self.children.len() > 128
        {
            return None;
        }
        let mut paths = BTreeSet::from([&self.parent]);
        let pairs = delimiters(w).ok()?;
        if !wrapped {
            self.private(w, &pairs)?;
        }
        let g = &self.group;
        let x = &self.axis;
        let header=format!("{g}=PlayerGroupActive();{x}=-1;while(true){{{x}=PlayerGroupNextPlayer({g},{x});if({x}<0){{break;}}");
        let needle = tokens(&header).ok()?;
        let mut hits = positions(w, &needle);
        let mut p = hits.next()? + needle.len();
        if hits.next().is_some() {
            return None;
        }
        let constructor = |p: usize, method: &str, arity: usize| -> Option<usize> {
            if w.get(p..p + 2)? != [method, "("] {
                return None;
            }
            let end = pairs[p + 1];
            let mut count = 1;
            if w[p + 2..end]
                .windows(2)
                .any(|s| matches!(s, ["+", "+"] | ["-", "-"]))
            {
                return None;
            }
            let mut j = p + 2;
            while j < end {
                match w[j] {
                    "," => count += 1,
                    "(" if matches!(
                        w[j - 1],
                        "DialogLastCreated"
                            | "ColorWithAlpha"
                            | "StringExternal"
                            | "StringToText"
                            | "Color"
                    ) =>
                    {
                        let last = pairs[j];
                        if w[j + 1..last].contains(&"(") {
                            return None;
                        }
                        j = last;
                    }
                    "(" | "=" | "?" | "[" | "{" | "}" | ";" => return None,
                    _ => {}
                }
                j += 1;
            }
            if count != arity || *w.get(end + 1)? != ";" {
                return None;
            }
            Some(end + 2)
        };
        p = constructor(p, "DialogCreate", 6)?;
        if w.get(p) == Some(&"DialogSetTitle") {
            if w.get(p + 2..p + 8)? != ["DialogLastCreated", "(", ")", ",", "StringExternal", "("] {
                return None;
            }
            p = constructor(p, "DialogSetTitle", 2)?;
        }
        let marker = p - 1;
        if marked {
            let code = self.marker();
            p = consume(w, p, &code)?;
        }
        p = consume(
            w,
            p,
            &format!(
                "{}=DialogLastCreated();",
                self.parent.replace("[i0]", &format!("[{x}]"))
            ),
        )?;
        for (path, kind) in &self.children {
            if !array(path)
                || !paths.insert(path)
                || !matches!(kind.as_str(), "Button" | "Label" | "Image")
            {
                return None;
            }
            let wrap = if wrapped { "UMSX_" } else { "" };
            let method = format!("{wrap}libNtve_gf_CreateDialogItem{kind}");
            if w.get(p + 2..p + 6)? != ["DialogLastCreated", "(", ")", ","] {
                return None;
            }
            let arity = match kind.as_str() {
                "Button" => 9,
                "Label" => 10,
                _ => 12,
            };
            p = constructor(p, &method, arity)?;
            p = consume(
                w,
                p,
                &format!(
                    "{}=DialogControlLastCreated();",
                    path.replace("[i0]", &format!("[{x}]"))
                ),
            )?;
        }
        (*w.get(p)? == "}").then_some(marker)
    }
}
fn consume(w: Words, p: usize, fragment: &str) -> Option<usize> {
    let needle = tokens(fragment).ok()?;
    w.get(p..)?.starts_with(&needle).then_some(p + needle.len())
}

pub fn verify(words: Words, rows: &[String]) -> Result<(), String> {
    stream::verify(words, rows)?;
    rows::verify(words, rows)?;
    let mut claims = BTreeSet::new();
    let mut approvals = BTreeSet::new();
    for row in rows {
        if let Some(verdict) = row.strip_prefix("Supported\tDialog\t") {
            if let Some((path, desc)) = verdict.split_once('\t') {
                if desc.starts_with(VERDICT) && !approvals.insert(path) {
                    return Err("Duplicate seat window approval".into());
                }
            }
        }
        let Some(data) = row.strip_prefix(TAG) else {
            continue;
        };
        let fields = data.split('\t').collect::<Vec<_>>();
        let [parent, axis, group, width, children] = fields.as_slice() else {
            return Err("Invalid seat window receipt".into());
        };
        let family = Family {
            parent: parent.to_string(),
            axis: axis.to_string(),
            group: group.to_string(),
            width: width.parse().map_err(|_| "Invalid seat count")?,
            children: children
                .split(',')
                .map(|s| s.split_once(':').map(|(k, p)| (p.into(), k.into())))
                .collect::<Option<_>>()
                .ok_or("Malformed seat member")?,
        };
        if !claims.insert(*parent) || family.publication(words, true, true).is_none() {
            return Err(format!(
                "Missing or ambiguous active player publication {parent}"
            ));
        }
        let key = family.key();
        let receiver = parent.replace("[i0]", "[umsOrderedIndex]");
        let index = r#"+"_"+IntToString(umsOrderedIndex)"#;
        let mut sequence = String::new();
        for (path, kind) in &family.children {
            let field = path.replace("[i0]", "[umsOrderedIndex]");
            let id = binding_key(path, "Control");
            let address = format!(r#""{id}"{index}"#);
            sequence += &format!(
                r#"if(!UMSF50_OrderedChild(umsOrderedPass,{receiver},umsOrderedLive,{address},{field},c_triggerControlType{kind},false)){{return false;}}if(umsOrderedPass==2){{{field}=DataTableGetInt(true,"UMS.ordered."+{address});}}"#
            );
        }
        verify_replay(
            words,
            &key,
            &receiver,
            &format!(r#""{key}"{index}"#),
            width,
            &family.guard(),
            family.children.len(),
            &sequence,
        )?;
    }
    if claims != approvals {
        return Err("Unmatched active player window evidence".into());
    }
    Ok(())
}

fn verify_replay(
    words: Words,
    key: &str,
    receiver: &str,
    address: &str,
    width: &str,
    guard: &str,
    count: usize,
    sequence: &str,
) -> Result<(), String> {
    let code = galaxy!("OrderedPanel50")
        .replace("// @choice_seen", "")
        .replace("// @choice_reset", "")
        .replace("// @setup", guard)
        .replace("@complete", "true")
        .replace("@width", width)
        .replace("@count", &count.to_string())
        .replace("@key", key)
        .replace("@owner", receiver)
        .replace("@address", address)
        .replace("@children", sequence);
    once(words, &code)?;
    for phase in 0..=3 {
        once(
            words,
            &format!(
                r#"if(!UMSF50_Ordered{key}({phase})){{return UMSF54_OrderIssue({phase},"UMSF50_Ordered{key}");}}"#
            ),
        )?;
    }
    Ok(())
}
