//! Validate the physical parent and all player-slot aliases in the same
//! packed Galaxy phases. Never join adjacent tokens to match a witness.
use super::{
    calls::{endpoints, lex},
    workers::{rows_of, Bodies},
    CHECK, RESET, SAVE,
};
use crate::{
    keys::binding_key,
    packed::{positions, Words},
    transfer::shared::window_validator,
};
use std::collections::{BTreeMap, BTreeSet};

type Check<T> = Result<T, String>;
pub type Factories = Vec<(String, (String, String, String))>;
type Set<'a> = BTreeSet<&'a str>;
const PREFIX: &str = "UMSF49_SharedWindow";
const PHASES: [&str; 4] = [SAVE, CHECK, RESET, "UMS_AutoRestore"];

fn unique(words: Words, code: &str) -> Check<usize> {
    let needle = lex(code)?;
    let mut hits = positions(words, &needle);
    match (hits.next(), hits.next()) {
        (Some(at), None) => Ok(at),
        _ => Err(format!(
            "Missing or repeated shared window operation {code}"
        )),
    }
}

fn first(words: Words, code: &str) -> Check<usize> {
    let needle = lex(code)?;
    let hit = positions(words, &needle).next();
    hit.ok_or_else(|| format!("Missing shared window operation {code}"))
}

fn template(words: Words, code: &str) -> Check<()> {
    let normal = lex(code)?;
    let linked = code.replace(
        "DataTableSetString(true,channel,",
        "DataTableSetString(true,UMSX_TableKey(channel),",
    );
    let indexed = lex(&linked)?;
    let mut hits = positions(words, &normal).count();
    if normal != indexed {
        hits += positions(words, &indexed).count();
    }
    if hits != 1 {
        return Err("Altered shared window or overlay validator".into());
    }
    Ok(())
}

fn local(word: &str) -> &str {
    match word
        .strip_prefix("umsLocal_")
        .map(|s| s.trim_end_matches('_'))
    {
        Some(k @ ("k" | "i0" | "p" | "mask")) => k,
        _ => word,
    }
}

fn section<'a>(words: Words<'a>, key: &str) -> Check<(usize, Words<'a>)> {
    let start = unique(words, &format!("k=\"{key}\";"))?;
    let tail = &words[start + 4..];
    let end = tail
        .windows(3)
        .position(|w| w[..2] == ["k", "="] && w[2].starts_with("\"A"))
        .unwrap_or(tail.len());
    Ok((start, &tail[..end]))
}

fn scalar(rows: &[String], check: Words, path: &str, key: &str, children: &[&str]) -> Check<()> {
    let members = |tags: &[&str]| -> Set<'_> {
        rows.iter()
            .filter_map(|row| {
                let mut cells = row.split('\t');
                let tag = cells.next()?;
                if !tags.contains(&tag) || cells.next()? != "Control" {
                    return None;
                }
                let name = cells.next()?;
                (cells.next()? == path).then_some(name)
            })
            .collect()
    };
    let buttons = members(&["BroadcastButton50"]);
    let art = members(&["SharedArtwork49", "DerivedArt50"]);
    if buttons.is_empty()
        || !buttons.is_disjoint(&art)
        || buttons.union(&art).copied().collect::<Set>() != children.iter().copied().collect()
    {
        return Err(format!("Invalid scalar window roster {path}"));
    }
    for child in children {
        let (_, body) = section(check, &binding_key(child, "Control"))?;
        for (mask, limit) in [("==0", ">1"), (">0", "<=1")] {
            first(
                body,
                &format!("(mask{mask}&&UMS_LoadInt(\"{key}Slots47\"){limit})"),
            )?;
        }
    }
    Ok(())
}

struct Window<'a> {
    path: &'a str,
    width: usize,
    derived: bool,
    children: Option<Vec<&'a str>>,
}

impl Window<'_> {
    fn validate(&self, words: Words, phases: &[Vec<&str>]) -> Check<()> {
        let path = self.path;
        let key = binding_key(path, "Dialog");
        let name = format!("{PREFIX}{key}");
        if self.width == 1 && self.children.is_none() {
            return Err(format!("Unclosed scalar window {path}"));
        }
        template(words, &window_validator(path, self.width)?)?;
        for (n, phase) in phases.iter().enumerate() {
            let (start, body) = section(phase, &key)?;
            let fallback = if n == 1 { "false" } else { "" };
            let guard = format!("if(!{name}({n},p,mask)){{return {fallback};}}");
            unique(phase, &guard)?;
            let at = unique(body, &guard)?;
            if self.derived && n == 1 {
                first(&phase[..start], &format!("p=UMSF47_Probe{key}();"))?;
            } else {
                first(body, &format!("while(i0<{})", self.width))?;
                first(body, &format!("p={path};"))?;
            }
            if n == 2 {
                if let Some(children) = &self.children {
                    self.retirement(phase, start + 4 + at, children, &key)?;
                }
            }
        }
        Ok(())
    }

    fn retirement(&self, prepare: Words, guard: usize, children: &[&str], key: &str) -> Check<()> {
        let var = format!("umsFuture{key}");
        let begin = unique(prepare, &format!("k=\"{key}\";"))?;
        let hold = unique(prepare, &format!("if(mask==0&&p>0){{{var}=p;}}"))?;
        let destroy = unique(
            prepare,
            &format!("if({var}>0){{UMS_RegisterDialog(\"{key}\",0);UMSX_DialogDestroy({var});}}"),
        )?;
        if !(begin < hold && hold < guard && guard < destroy) {
            return Err(format!("Unsafe shared retirement {}", self.path));
        }
        // The child's declaration order in the manifest is the layer order.
        let mut previous = guard;
        for child in children {
            first(&prepare[..destroy], &format!("{child}=p;"))?;
            if self.derived {
                let pos = unique(
                    prepare,
                    &format!("p=UMSF47_Shared{}(p);", binding_key(child, "Control")),
                )?;
                if pos <= previous {
                    return Err(format!("Changed overlay layer order {}", self.path));
                }
                previous = pos;
            }
        }
        Ok(())
    }
}

pub fn verify(words: Words, rows: &[String], factories: &Factories) -> Check<()> {
    let lines: Set = rows.iter().map(String::as_str).collect();
    let mut derived = Set::new();
    let mut art = Set::new();
    for [role, path, host, _] in rows_of(rows, "DerivedArt50")? {
        if role != "Control"
            || !art.insert(path)
            || !lines.contains(format!("SharedUI\tDialog\t{host}\tDerived parent").as_str())
        {
            return Err(format!("Invalid overlay host {host}"));
        }
        derived.insert(host);
    }
    let claims = |kind: &str, prefix: &str| -> Set<'_> {
        rows.iter()
            .filter_map(|row| {
                let mut cells = row.split('\t');
                if cells.next()? != "Supported" || cells.next()? != kind {
                    return None;
                }
                let path = cells.next()?;
                cells.next()?.starts_with(prefix).then_some(path)
            })
            .collect()
    };
    if claims("Control", "Shared overlay ") != art {
        return Err("Missing shared overlay evidence".into());
    }
    if !derived.is_empty() {
        template(words, galaxy!("OverlayImage50"))?;
    }
    let mut closed = claims("Dialog", "Closed shared window.");
    closed.extend(&derived);
    let mut windows = BTreeMap::new();
    for [kind, path, size] in rows_of(rows, "SharedWindow49")? {
        let root = path.strip_suffix("[i0]");
        let width = size.parse::<usize>().unwrap_or_default();
        let overlay = derived.contains(path);
        let valid = if overlay {
            width == 1
        } else if root.is_some() {
            (2..=30).contains(&width)
        } else {
            width == 1
                && !path.is_empty()
                && path
                    .chars()
                    .enumerate()
                    .all(|(i, c)| c == '_' || c.is_alphabetic() || i > 0 && c.is_ascii_digit())
        };
        let factory = factories.iter().any(|(name, (role, parent, creator))| {
            name == path && role == "Dialog" && parent == "-" && creator == "DialogCreate"
        });
        if !valid
            || kind != "Dialog"
            || !factory
            || size != width.to_string()
            || windows
                .insert(
                    path,
                    Window {
                        path,
                        width,
                        derived: overlay,
                        children: None,
                    },
                )
                .is_some()
        {
            return Err(format!("Bad shared window {path}"));
        }
    }
    for [kind, path, callback, count] in rows_of(rows, "SharedRetire49")? {
        let Some(window) = windows.get_mut(path) else {
            return Err(format!("Missing shared window {path}"));
        };
        let root = path.strip_suffix("[i0]").unwrap_or(path);
        let trigger = format!("\tSingle startup binding {callback}, TriggerAddEventMapInit.");
        let children: Vec<_> = factories
            .iter()
            .filter_map(|(name, (_, parent, _))| (parent == root).then_some(name.as_str()))
            .collect();
        if kind != "Dialog"
            || !closed.remove(path)
            || callback.is_empty()
            || rows
                .iter()
                .filter(|r| r.starts_with("Supported\ttrigger\t") && r.contains(&trigger))
                .count()
                != 1
            || count != children.len().to_string()
            || children.iter().any(|child| {
                !lines.contains(format!("SharedOwnerCheck\tControl\t{child}\t{path}").as_str())
            })
        {
            return Err(format!("Incomplete shared window family {path}"));
        }
        window.children = Some(children);
    }
    if !closed.is_empty() {
        return Err("Missing shared retirement proof".into());
    }
    let actual: Set = words
        .iter()
        .copied()
        .filter(|w| w.starts_with(PREFIX))
        .collect();
    let expected: BTreeSet<_> = windows
        .keys()
        .map(|path| format!("{PREFIX}{}", binding_key(path, "Dialog")))
        .collect();
    if expected.len() != windows.len()
        || !actual
            .iter()
            .copied()
            .eq(expected.iter().map(String::as_str))
    {
        return Err("Missing shared window claims".into());
    }
    if windows.is_empty() {
        return Ok(());
    }
    let bodies = Bodies::new(words, &endpoints(words)?);
    for name in &expected {
        bodies.get(name)?;
    }
    let phases = PHASES
        .iter()
        .map(|name| Ok(bodies.get(name)?.iter().map(|t| local(t)).collect()))
        .collect::<Check<Vec<Vec<_>>>>()?;
    for window in windows.values() {
        if let Some(children) = &window.children {
            if window.width == 1 {
                scalar(
                    rows,
                    &phases[1],
                    window.path,
                    &binding_key(window.path, "Dialog"),
                    children,
                )?;
            }
        }
        window.validate(words, &phases)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn word_boundaries_duplicates_and_adjacent_fields() {
        assert!(unique(
            &["k", "=", "\"A1\"", ";", "k", "=", "\"A1\"", ";"],
            "k=\"A1\";"
        )
        .is_err());
        assert!(unique(&["re", "turn", ";"], "return;").is_err());
        let words = lex("k=\"A1\"; p=panel; k=\"A2\"; p=wrong;").unwrap();
        let (_, body) = section(&words, "A1").unwrap();
        assert_eq!(body, ["p", "=", "panel", ";"]);
        assert!(first(body, "p=wrong;").is_err());
    }
    #[test]
    fn extra_substituted_and_unreported_helpers_are_rejected() {
        let text = window_validator("panels[i0]", 2).unwrap();
        let words = lex(&text).unwrap();
        assert!(verify(&words, &[], &vec![]).is_err());
        template(&words, &text).unwrap();
        assert!(template(&words, &text.replace("int membership", "string membership")).is_err());
        assert!(template(&words.repeat(2), &text).is_err());
    }
}
