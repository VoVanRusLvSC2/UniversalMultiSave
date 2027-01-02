//! Render the shared chronological journal for independent windows and
//! families. The journal must rebuild peers in creation order, even when
//! equal-priority windows were interleaved by different handlers.
use super::{ascii_json, Names};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};

pub type Member = (String, String, Option<String>);
pub type Children = BTreeMap<String, Vec<(String, String, String)>>;

pub fn history(count: usize, families: bool) -> String {
    let source = galaxy!("ArtHistory49");
    let body = if families || count > 1 {
        source.replace("    // @append", galaxy!("ArtAppend49"))
    } else {
        source.to_owned()
    };
    body.replace("\r\n", "\n")
}

fn parts(source: &'static str) -> BTreeMap<&'static str, String> {
    let mut parts = BTreeMap::<_, Vec<&str>>::new();
    let mut current = "";
    for line in source.lines() {
        if line.starts_with('@') {
            current = line;
        } else {
            parts.entry(current).or_default().push(line);
        }
    }
    parts
        .into_iter()
        .map(|(k, lines)| (k, lines.join("\n")))
        .collect()
}

pub fn order(members: &[Member], families: bool) -> String {
    let mut members = members.iter().collect::<Vec<_>>();
    members.sort_by_key(|m| &m.0);
    let mut body = galaxy!("ArtOrder49").replace("\r\n", "\n");
    for (marker, fragment) in parts(galaxy!("ArtOrderMember49")) {
        let mut branches = Vec::new();
        for (path, key, factory) in &members {
            let mut line = fragment.replace("@key", key).replace("@owner", path);
            if marker == "@push" {
                if let Some(factory) = factory {
                    line = line.replace(&format!("UMSX_UI{key}()"), factory);
                }
                if families {
                    let old = format!("old={path};");
                    line = line.replace(&old, &format!("{old} if (old>0) {{ UMSF50_Keep(key); }}"));
                }
            }
            if !branches.is_empty() && matches!(marker, "@count" | "@pop" | "@push") {
                line = line.replacen("if (key==", "else if (key==", 1);
            }
            branches.push(line);
        }
        body = body.replace(marker, &branches.join("\n"));
    }
    body
}

pub fn family(members: &[Member], children: &Children) -> Result<Vec<String>, String> {
    let keys = members
        .iter()
        .map(|(p, k, _)| (p, k))
        .collect::<HashMap<_, _>>();
    if keys.len() != members.len() || keys.len() != children.len() {
        return Err("Incomplete family member keys".into());
    }
    let parts = parts(galaxy!("FamilyMember50"));
    let mut keep = Vec::new();
    let mut records = Vec::new();
    let mut trims = Vec::new();
    for (path, controls) in children {
        let key = keys
            .get(path)
            .ok_or_else(|| format!("Missing family member {path}"))?;
        let section = |name: &str| parts[name].replace("@key", key).replace("@owner", path);
        let mut pop = Vec::new();
        let mut reads = Vec::new();
        let mut seeds = Vec::new();
        for (i, (field, kind, child)) in controls.iter().enumerate() {
            let expand = |name: &str| {
                section(name)
                    .replace("@field", field)
                    .replace("@kind", kind)
                    .replace("@child", child)
                    .replace("@suffix", &format!("_C{i}"))
            };
            keep.push(expand("@keep"));
            pop.push(expand("@pop"));
            reads.push(expand("@check"));
            if kind == "c_triggerControlTypeProgressBar" {
                seeds.push(expand("@seed"));
            }
        }
        records.push(
            section("@family")
                .replace("        // @members", &reads.join("\n"))
                .replace("    // @seeds", &seeds.join("\n")),
        );
        // The global sequence is responsible for growth. Local workers
        // can only release a suffix of the stack and rebind its survivors.
        let (trim, _) = galaxy!("ArtPrepare49")
            .split_once("    while (count<target)")
            .unwrap();
        let trim = trim
            .replace(
                "        @owner=previous;",
                &format!("        @owner=previous;\n{}", pop.join("\n")),
            )
            .replace("@key", key)
            .replace("@owner", path);
        trims.push(format!("{trim}    return count==target;\n}}"));
    }
    const DECL: &str = "bool UMSF50_FamilyHistory(";
    let (a, b) = galaxy!("FamilyHistory50").split_once(DECL).unwrap();
    let mut capture = a.replace("    // @keep", &keep.join("\n"));
    if children.values().flatten().any(|(_, kind, _)| {
        matches!(
            kind.as_str(),
            "c_triggerControlTypePulldown" | "c_triggerControlTypeListBox"
        )
    }) {
        let save = "UMSX_Control(address,id,true);";
        if capture.matches(save).count() != 1 {
            return Err("Missing archived list capture site".into());
        }
        capture=capture.replace(save, &format!("if (kind==c_triggerControlTypeListBox || kind==c_triggerControlTypePulldown) {{ UMSF50_ListCapture(address,id,kind); }}\n        {save}"));
    }
    let mut code = vec![history(members.len(), true), capture];
    code.extend(trims);
    code.push(order(members, true));
    code.push(format!(
        "{DECL}{}",
        b.replace("    // @families", &records.join("\n"))
    ));
    Ok(code.into_iter().map(|s| s.replace("\r\n", "\n")).collect())
}

pub fn certify(pending: HashMap<String, usize>, paths: Names) -> Vec<(usize, String)> {
    if !paths.iter().all(|p| pending.contains_key(p)) {
        return vec![];
    }
    let mut edits=paths.into_iter().map(|path|(pending[&path],format!("Supported\tDialog\t{path}\tPrivate artwork window. Immutable artwork, ordered history, lifetime, layout and audience checked."))).collect::<Vec<_>>();
    edits.sort_unstable();
    edits
}

/// Only the instrumented NativeLib call targets may differ after packing.
/// A literal, an identifier reference or a callback name must stay intact.
pub fn fingerprint(words: &[&str]) -> String {
    let normalized = words
        .iter()
        .enumerate()
        .map(|(i, &word)| {
            if matches!(
                word,
                "UMSX_libNtve_gf_CreateDialogItemLabel"
                    | "UMSX_libNtve_gf_CreateDialogItemButton"
                    | "UMSX_libNtve_gf_CreateDialogItemImage"
                    | "UMSX_libNtve_gf_CreateDialogItemCheckBox"
                    | "UMSX_libNtve_gf_SetDialogItemStyle"
            ) && words.get(i + 1) == Some(&"(")
            {
                &word[5..]
            } else {
                word
            }
        })
        .collect::<Vec<_>>();
    format!(
        "{:x}",
        Sha256::digest(ascii_json(&serde_json::json!(normalized)))
    )
}

pub const HISTORY_KINDS: &[&str] = &[
    "c_triggerControlTypeImage",
    "c_triggerControlTypeButton",
    "c_triggerControlTypeLabel",
    "c_triggerControlTypeCheckBox",
    "c_triggerControlTypeProgressBar",
];
/// Before packing, constructors can be raw or fully instrumented. A
/// mixture would cause the journal to silently miss part of the writes.
pub fn matches(body: &[&str], digest: &str, packed: bool) -> bool {
    match_constructor(body, digest, packed, false)
}

/// At least one publication must be in a lowered worker. The second can
/// be a retained source function or another independently lowered trigger.
/// Use the same canonical order when producing and checking the evidence.
pub(crate) fn factory_pair<'a>(a: &'a str, b: &'a str) -> Option<(&'a str, &'a str)> {
    let worker = |s: &str| {
        s.strip_prefix("UMSW_Run")
            .and_then(|n| n.parse::<usize>().ok())
    };
    if a == b || a.is_empty() || b.is_empty() {
        return None;
    }
    match (worker(a), worker(b)) {
        (Some(i), Some(j)) if i < j => Some((a, b)),
        (Some(i), Some(j)) if j < i => Some((b, a)),
        (Some(_), None) if !b.starts_with("UMSW_Run") => Some((a, b)),
        (None, Some(_)) if !a.starts_with("UMSW_Run") => Some((b, a)),
        _ => None,
    }
}

// A lowered worker may already use the short fade observer while its
// original map function is still in the native phase.
pub fn repeated_matches(body: &[&str], digest: &str, packed: bool) -> bool {
    match_constructor(body, digest, packed, true)
}

/// A stock image may consume the window cursor before the window is
/// published. The journal must run on its first owner argument, before
/// any child global can lose the ID of the previous generation.
pub fn early_owner<'a>(body: &[&'a str], parent: &str) -> Option<(Vec<&'a str>, usize)> {
    let bind = body
        .windows(6)
        .position(|w| w == [parent, "=", "DialogLastCreated", "(", ")", ";"])?;
    let start = body[..bind].iter().rposition(|w| *w == "DialogCreate")?;
    let start = if body[..start].ends_with(&["if", "("]) {
        start - 2
    } else {
        start
    };
    // The replay factory checks allocation failures. The map worker
    // retains the original native calls without the generated guards.
    let prefix = super::builder_surfaces::records::indexed::unguard(&body[start..bind + 6])?;
    let arg = prefix.windows(6).position(|w| {
        matches!(
            w[0],
            "libNtve_gf_CreateDialogItemImage" | "UMSX_libNtve_gf_CreateDialogItemImage"
        ) && w[1..] == ["(", "DialogLastCreated", "(", ")", ","]
    })? + 2;
    Some((prefix, arg))
}

/// The same operation may be encountered before observer insertion, after
/// lowering to a worker, or in the packed script. Keep the observer bit
/// separate from the canonical name used for recipe comparisons.
pub(super) fn constructor_call(op: &str, repeated: bool) -> Option<(&str, bool)> {
    let raw = op.strip_prefix("UMSX_");
    let name = raw.unwrap_or(op);
    if repeated && (op == "UMSX_Fade" || name == "DialogControlFadeTransparency") {
        return Some(("UMSX_Fade", raw.is_some()));
    }
    crate::observers::TARGETS
        .contains(&name)
        .then_some((name, raw.is_some()))
}

fn match_constructor(body: &[&str], digest: &str, packed: bool, repeated: bool) -> bool {
    let mut wrapped = packed.then_some(true);
    let mut original = body.to_vec();
    for (i, pair) in body.windows(2).enumerate() {
        if pair[1] != "(" {
            continue;
        }
        let Some((name, observed)) = constructor_call(pair[0], repeated) else {
            continue;
        };
        if wrapped.is_some_and(|mode| mode != observed) {
            return false;
        }
        wrapped = Some(observed);
        original[i] = name;
    }
    fingerprint(&original) == digest
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_packed_fade_adapters_preserve_the_same_constructor() {
        let body = [
            "UMSX_libNtve_gf_CreateDialogItemButton",
            "(",
            ")",
            ";",
            "UMSX_Fade",
            "(",
            ")",
            ";",
        ];
        let digest = fingerprint(&body);
        let mut copy = body;
        copy[4] = "UMSX_DialogControlFadeTransparency";
        assert!(repeated_matches(&copy, &digest, true));
        assert!(repeated_matches(&body, &digest, true));
        copy[4] = "DialogControlFadeTransparency";
        assert!(!repeated_matches(&copy, &digest, true));
        assert!(!repeated_matches(&copy, &digest, false));
    }
    #[test]
    fn fingerprint_preserves_utf16_and_only_normalizes_calls() {
        let mut words = [
            "UMSX_libNtve_gf_CreateDialogItemLabel",
            "(",
            "\"К🪐\"",
            "UMSX_libNtve_gf_SetDialogItemStyle",
        ];
        let digest = fingerprint(&words);
        assert_eq!(
            digest,
            "1bc9be59efd53680bbb922aaaa45547561ad386b6fc75f02636871f9759a4471"
        );
        words[0] = &words[0][5..];
        assert_eq!(digest, fingerprint(&words));
        words[3] = &words[3][5..];
        assert_ne!(digest, fingerprint(&words));
    }
}
