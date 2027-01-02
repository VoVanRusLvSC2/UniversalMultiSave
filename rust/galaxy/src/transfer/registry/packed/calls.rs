//! Consume each expected check exactly once. Work over Galaxy tokens so a
//! comment or a user-authored string cannot satisfy a runtime contract.
use super::{Witness, CHECK, PREP, RESET, SAVE};
use crate::delimiters::Delimiters;

pub(super) fn lex(source: &str) -> Result<Vec<&str>, String> {
    crate::tokens(source)
        .map(|token| token.map(|t| t.text).map_err(|e| e.to_string()))
        .collect()
}

fn preceding(words: &[&str], i: usize, needle: &[&str]) -> bool {
    i >= needle.len() && &words[i - needle.len()..i] == needle
}

pub(super) fn endpoints(words: &[&str]) -> Result<Vec<usize>, String> {
    let mut ends = vec![0; words.len()];
    let mut stack = Delimiters::default();
    for (i, &word) in words.iter().enumerate() {
        if let Some(start) = stack.push(word, i + 1, i).map_err(|e| e.to_string())? {
            ends[start] = i;
        }
    }
    stack.finish().map_err(|e| e.to_string())?;
    Ok(ends)
}

pub(super) fn button_args(
    words: &[&str],
    ends: &[usize],
    open: usize,
    owner: &str,
) -> Result<bool, String> {
    let end = ends[open];
    let expected = format!("{owner},");
    if !words[open + 1..end].starts_with(&lex(&expected)?) {
        return Ok(false);
    }
    // Check arity without counting commas nested in string or function arguments.
    let mut count = 0;
    let mut pos = open + 1;
    let mut start = pos;
    while pos < end {
        if words[pos] == "," {
            if start == pos {
                return Ok(false);
            }
            count += 1;
            start = pos + 1;
        }
        pos = ends[pos].max(pos) + 1;
    }
    Ok(count == 8 && start < end)
}

impl Witness {
    fn templates(&self, words: &[&str]) -> Result<(), String> {
        if !self.hosts.is_empty() || words.contains(&"UMSF50_RelativeHost") {
            let expected = lex(galaxy!("RelativeHost50"))?;
            let mut starts = words
                .windows(2)
                .enumerate()
                .filter(|(_, pair)| *pair == ["bool", "UMSF50_RelativeHost"]);
            let Some((i, _)) = starts.next() else {
                return Err("Missing relative dialog guard".into());
            };
            if self.hosts.is_empty()
                || starts.next().is_some()
                || !words[i..].starts_with(&expected)
            {
                return Err("Changed relative dialog guard".into());
            }
        }
        if self.check_direct_edits {
            let expected = lex(galaxy!("GraphControl49"))?;
            if words
                .windows(expected.len())
                .filter(|slice| *slice == expected)
                .count()
                != 1
            {
                return Err("Missing or changed edit input readback".into());
            }
        }
        if self.check_lists {
            let expected = lex(galaxy!("RegisteredList50"))?;
            if words
                .windows(expected.len())
                .filter(|v| *v == expected)
                .count()
                != 1
            {
                return Err("Changed registered list capture".into());
            }
        }
        Ok(())
    }

    pub fn verify(mut self, words: &[&str]) -> Result<(), String> {
        self.templates(words)?;
        let ends = endpoints(words)?;
        for (i, &name) in words.iter().enumerate() {
            let phase = match name {
                PREP => PREP,
                CHECK => CHECK,
                SAVE => SAVE,
                RESET => RESET,
                _ => continue,
            };
            if words.get(i + 1) != Some(&"(") {
                continue;
            }
            let start = ends[i + 1] + 1;
            if words.get(start) != Some(&"{") {
                continue;
            }
            let mut current = "";
            let mut layout = false;
            for j in start + 1..ends[start] {
                let op = words[j];
                if preceding(words, j, &["k", "="]) {
                    current = if op.starts_with("\"A") { op } else { "" };
                }
                if op == "UMSX_EndLayout"
                    && words[j..].starts_with(&["UMSX_EndLayout", "(", ")", ";"])
                {
                    layout = true;
                }
                if !matches!(
                    op,
                    "UMSF50_ListCapture"
                        | "UMSF49_SaveEmptyWindow"
                        | "UMSF49_EmptyWindow"
                        | "UMSF50_RelativeHost"
                        | "UMSF49_WindowSurface"
                        | "UMSF49_GridAnchor"
                        | "UMSF49_BuilderAnchor"
                        | "UMSF49_Built"
                        | "UMSF49_Registered"
                ) {
                    continue;
                }
                if words.get(j + 1) != Some(&"(") {
                    return Err(format!("Missing arguments for {op}"));
                }
                let close = ends[j + 1];
                let args = words[j + 2..close].concat();
                let after = &words[close + 1..];
                let token = || (phase, current.to_owned());
                let guard = preceding(words, j, &["if", "(", "!"]);
                // A correct call with its failure branch deleted (or
                // returning true) would report a successful corrupt load.
                if matches!(phase, PREP | CHECK)
                    && (!guard || !after.starts_with(&[")", "{", "return", "false", ";", "}"]))
                {
                    return Err(format!("Missing failure guard for {op} in {phase}"));
                }
                if phase == PREP && !layout {
                    return Err(format!("Premature {op} before layout drain"));
                }
                match op {
                    "UMSF50_ListCapture" => {
                        if let Some(expected) = self.shared_lists.remove(current) {
                            let variable =
                                lex(expected.split(',').nth(1).ok_or("Unknown list capture")?)?;
                            let mut condition = vec!["if", "("];
                            condition.extend(variable);
                            condition.extend([">", "0", ")", "{"]);
                            if phase != SAVE
                                || expected != args
                                || !preceding(words, j, &condition)
                                || !after.starts_with(&[";", "}"])
                            {
                                return Err("Changed shared list capture target".into());
                            }
                        } else if phase != SAVE
                            || self.lists.remove(current).as_ref() != Some(&args)
                            || words[j - 1] != ";"
                        {
                            return Err("Changed registered list capture target".into());
                        }
                    }
                    "UMSF49_SaveEmptyWindow" | "UMSF49_EmptyWindow" => {
                        let path = self
                            .empty
                            .remove(&token())
                            .ok_or_else(|| format!("Unknown empty window binding in {phase}"))?;
                        let valid = if phase == SAVE {
                            op == "UMSF49_SaveEmptyWindow" && args == format!("k,{path}")
                        } else {
                            op == "UMSF49_EmptyWindow"
                                && args == "k"
                                && words[j - 1] == "="
                                && preceding(words, j - 1, &lex(&path)?)
                        };
                        if !valid {
                            return Err(format!("Wrong empty window binding for {path}"));
                        }
                    }
                    _ if phase == SAVE || phase == RESET => {
                        return Err(format!("Unexpected {op} during {phase}"))
                    }
                    "UMSF50_RelativeHost" => {
                        if phase != CHECK || self.hosts.remove(current).as_ref() != Some(&args) {
                            return Err("Invalid relative dialog preflight".into());
                        }
                    }
                    "UMSF49_WindowSurface" => {
                        if self.windows.remove(&token()).as_ref() != Some(&args) {
                            return Err(format!("Wrong registered dialog check in {phase}"));
                        }
                    }
                    "UMSF49_GridAnchor" => {
                        if self.grids.remove(&token()).as_ref() != Some(&args) {
                            return Err(format!("Wrong grid sibling check in {phase}"));
                        }
                    }
                    "UMSF49_BuilderAnchor" => {
                        let k = if phase == PREP { current } else { words[j + 2] };
                        if self.anchors.remove(&(phase, k.into())).as_ref() != Some(&args) {
                            return Err(format!("Wrong sibling check in {phase}"));
                        }
                    }
                    "UMSF49_Built" => {
                        let expected = if phase == CHECK && words[j + 2].starts_with('"') {
                            self.literal.remove(words[j + 2])
                        } else {
                            self.builders.remove(&token())
                        };
                        if expected.as_ref() != Some(&args) {
                            return Err(format!("Wrong parent builder check in {phase}"));
                        }
                    }
                    "UMSF49_Registered" => {
                        if self.registered.remove(&token()).as_ref() != Some(&args) {
                            return Err(format!("Wrong registered control check in {phase}"));
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }
        if !self.lists.is_empty() || !self.shared_lists.is_empty() {
            return Err("Missing registered list capture".into());
        }
        if !self.hosts.is_empty() {
            return Err("Missing relative dialog preflight".into());
        }
        if [
            &self.empty,
            &self.windows,
            &self.registered,
            &self.builders,
            &self.grids,
            &self.anchors,
        ]
        .iter()
        .any(|items| !items.is_empty())
            || !self.literal.is_empty()
        {
            return Err("Missing registered control check".into());
        }
        Ok(())
    }
}

pub(super) fn locate(words: &[&str], code: &str) -> Result<Option<usize>, String> {
    let needle = lex(code)?;
    if needle.is_empty() {
        return Err("Empty UI witness".into());
    }
    Ok(words
        .windows(needle.len())
        .position(|slice| slice == needle))
}
pub(super) fn has(words: &[&str], code: &str) -> Result<bool, String> {
    Ok(locate(words, code)?.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::registry::packed::key;
    use crate::transfer::Names;
    use std::collections::HashSet;

    fn verify(code: &str) -> Result<(), String> {
        let rows = [
            "Supported\tControl\tx\tRegistered stock control.".into(),
            "RegisteredControl49\tControl\tx\tp\tc_triggerControlTypeButton\tconstructor".into(),
            "WidgetPreflight\tControl\tx\tp".into(),
            "WidgetPreflight\tDialog\tp\t-".into(),
            "OwnedPosition\tControl\tx".into(),
        ];
        Witness::from_rows(&rows, &Names::new(), &HashSet::new())?.verify(&lex(code)?)
    }

    #[test]
    fn checks_require_matching_keys_and_real_failure_paths() {
        let id = key("x", "Control");
        let probe =
            "if (!UMSF49_Registered(k,x,p,c_triggerControlTypeButton,false)) {return false;}";
        let code=format!("bool UMSX_Prepare(){{UMSX_EndLayout();k={id};{probe} return true;}}
            bool UMS_AutoCheckFields(){{k={id};if (!UMSF49_Registered(k,0,0,c_triggerControlTypeButton,true)) {{return false;}} return true;}}");
        verify(&code).unwrap();
        for change in [
            code.replace(probe, ""),
            code.replace(probe, &format!("/* {probe} */")),
            code.replace(probe, &format!("{probe} {probe}")),
            code.replacen(&id, "\"Ainvalid\"", 1),
            code.replacen("return false;", "return true;", 1),
            code.replace("k,x,p,", "k,x,q,"),
            code.replace("k,0,0,", "k,x,p,"),
            code.replace("UMSX_EndLayout();", ""),
            code.replace("k=", "unrelated="),
        ] {
            assert!(verify(&change).is_err(), "{change}");
        }
    }
}
