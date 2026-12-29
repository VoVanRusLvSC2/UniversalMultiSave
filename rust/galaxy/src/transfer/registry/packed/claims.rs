//! Validate ownership at creation, not only inside the generated restore
//! callback. Replayed claims cannot make up for a missing original writer.
use super::{
    calls::{endpoints, lex},
    workers::Bodies,
};
use crate::keys::binding_key;
use std::collections::{HashMap, HashSet};

type Check<T> = Result<T, String>;
pub type Factories = HashMap<String, (String, String, String)>;

fn key(path: &str, kind: &str) -> String {
    format!("\"{}\"", binding_key(path, kind))
}
fn boundary(words: &[&str], end: usize) -> usize {
    words[..end]
        .iter()
        .rposition(|w| matches!(*w, ";" | "{" | "}"))
        .map_or(0, |v| v + 1)
}
fn digits(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit())
}

pub fn separate(words: &mut [&str], sites: &HashSet<String>) -> Check<()> {
    let ends = endpoints(words)?;
    exclude_replays(words, &ends, sites)
}
fn exclude_replays(words: &mut [&str], ends: &[usize], sites: &HashSet<String>) -> Check<()> {
    if sites.is_empty() {
        return Ok(());
    }
    let index = Bodies::new(words, ends);
    let mut masked = Vec::new();
    for site in sites {
        let name = format!("UMSW49_PrepareWindow{site}");
        let Some(range) = index.ranges.get(name.as_str()) else {
            continue;
        };
        let &(start, stop) = range
            .as_ref()
            .ok_or_else(|| format!("Repeated wait function {name}"))?;
        let mut seen = HashSet::new();
        for j in start..stop {
            if words[j] != "UMSL47_Claim" {
                continue;
            }
            let left = boundary(words, j);
            let right = ends[j + 1];
            if left == j
                || words[j - 1] != "="
                || right < j + 5
                || words.get(right - 4..right + 2)
                    != Some(&["UMSL47_RegisterControl", "(", "child", ")", ")", ";"])
            {
                return Err(format!("Invalid replay in {name}"));
            }
            let mut original = words[left..right - 4].to_vec();
            original.extend(["UMSL47_DialogControlLastCreated", "(", ")", ")", ";"]);
            let worker = index.get(&format!("UMSW_Run{site}"))?;
            if worker
                .windows(original.len())
                .filter(|w| *w == original)
                .count()
                != 1
                || !seen.insert(original)
            {
                return Err(format!(
                    "Unmatched window replay in {name}: {}",
                    words[j + 2]
                ));
            }
            masked.push(j);
        }
    }
    for i in masked {
        words[i] = ""
    }
    Ok(())
}

fn assignment(words: &[&str], ends: &[usize], i: usize, path: &str, kind: &str) -> Check<()> {
    let mut cursor = i + 3;
    let mut target = Vec::new();
    for token in lex(path)? {
        if target.last() == Some(&"[") && !digits(token) {
            if words.get(cursor..cursor + 5) != Some(&["+", "\"_\"", "+", "IntToString", "("]) {
                return Err(format!("Missing UI coordinate for {path}"));
            }
            let end = ends[cursor + 4];
            let sub = &words[cursor + 5..end];
            if sub.is_empty() {
                return Err(format!("Empty UI coordinate for {path}"));
            }
            target.extend_from_slice(sub);
            cursor = end + 1;
        } else {
            target.push(token)
        }
    }
    target.push("=");
    if !words[..i].ends_with(&target) || (i > target.len() && words[i - target.len() - 1] == ".") {
        return Err(format!("Incorrect UI assignment for {path}"));
    }
    let control = kind == "Control";
    if words.get(cursor..cursor + 3) != Some(&[",", if control { "true" } else { "false" }, ","]) {
        return Err(format!("Incorrect UI type for {path}"));
    }
    let prefix = if control {
        "UMSL47_DialogControl"
    } else {
        "UMSL47_Dialog"
    };
    let suffix = words.get(cursor + 3).and_then(|v| v.strip_prefix(prefix));
    let valid = matches!(suffix, Some("Create" | "LastCreated"))
        || control
            && matches!(
                suffix,
                Some("CreateFromTemplate" | "CreateInPanel" | "CreateInPanelFromTemplate")
            );
    if !valid || words.get(cursor + 4) != Some(&"(") || ends[cursor + 4] + 1 != ends[i + 1] {
        return Err(format!(
            "Untracked constructor for {path} ({})",
            words[i + 2]
        ));
    }
    Ok(())
}

fn item(name: &str) -> bool {
    matches!(
        name.strip_prefix("libNtve_gf_CreateDialogItem"),
        Some("Label" | "Image" | "Button" | "CheckBox")
    )
}
fn branch(words: &[&str], ends: &[usize], i: usize) -> Check<()> {
    let key = words[i + 2];
    if !words[..i].ends_with(&[")", ";"])
        || !words[i + 3..].starts_with(&[
            ",",
            "true",
            ",",
            "UMSL47_DialogControlLastCreated",
            "(",
            ")",
            ")",
            ";",
        ])
    {
        return Err(format!("Detached branch stamp {key}"));
    }
    // Scan only this preceding call, skipping any nested expressions.
    let mut j = boundary(words, i - 1);
    while j < i - 2 && ends[j] != i - 2 {
        j += 1
    }
    if j == 0 || j >= i - 2 || !item(words[j - 1].strip_prefix("UMSX_").unwrap_or(words[j - 1])) {
        return Err(format!("Unverified branch creator {key}"));
    }
    Ok(())
}

fn sites(rows: &[String]) -> HashSet<String> {
    rows.iter()
        .filter_map(|r| {
            r.strip_prefix("WindowRecipe49\t")?
                .split('\t')
                .next()
                .map(str::to_owned)
        })
        .collect()
}

pub fn observed(sources: &[String], rows: &[String]) -> Check<usize> {
    let mut expected = HashMap::new();
    let mut branches = HashMap::new();
    let mut cells = HashMap::new();
    let sites = sites(rows);
    let mut panels = Vec::new();
    for row in rows {
        let mut fields = row.splitn(4, '\t');
        let Some(
            tag @ ("ObservedCell48" | "BranchClaim48" | "DirectClaim48" | "GuardedClaim48"
            | "PanelRoot49"),
        ) = fields.next()
        else {
            continue;
        };
        let (Some(kind), Some(path), Some(last)) = (fields.next(), fields.next(), fields.next())
        else {
            return Err(format!("Invalid {tag} row"));
        };
        let k = key(path, kind);
        match tag {
            "PanelRoot49" => panels.push(last),
            "ObservedCell48" | "BranchClaim48" => {
                let (required, counts) = if tag == "ObservedCell48" {
                    ("Dialog", &mut cells)
                } else {
                    ("Control", &mut branches)
                };
                let n = last.parse::<usize>().unwrap_or_default();
                if kind != required || !digits(last) || n == 0 || counts.insert(k, n).is_some() {
                    return Err(format!("Invalid {tag} count for {path}"));
                }
            }
            _ => {
                if !matches!(kind, "Control" | "Dialog")
                    || expected.insert(k, (path, kind)).is_some()
                {
                    return Err(format!("Invalid UI claim entry for {path}"));
                }
            }
        }
    }
    for host in panels {
        if *expected
            .entry(key(host, "Dialog"))
            .or_insert((host, "Dialog"))
            != (host, "Dialog")
        {
            return Err(format!("Conflicting panel dialog {host}"));
        }
    }
    let total = expected.len() + branches.len();
    let mut found = HashSet::new();
    for source in sources.iter().filter(|s| s.contains("UMSL47_Claim")) {
        let mut words = lex(source)?;
        let ends = endpoints(&words)?;
        exclude_replays(&mut words, &ends, &sites)?;
        for (i, w) in words.windows(3).enumerate() {
            if w[0] != "UMSL47_Claim" || w[1] != "(" {
                continue;
            }
            if let Some(n) = branches.get_mut(w[2]) {
                branch(&words, &ends, i)?;
                *n = n.checked_sub(1).ok_or("Repeated branch stamp")?;
            } else if let Some((k, &(path, kind))) = expected.get_key_value(w[2]) {
                assignment(&words, &ends, i, path, kind)?;
                if let Some(n) = cells.get_mut(k) {
                    *n = n.checked_sub(1).ok_or("Repeated observed cell claim")?;
                }
                found.insert(k);
            }
        }
    }
    if cells.values().any(|n| *n != 0) {
        return Err("Missing or repeated observed cell claim".into());
    }
    if found.len() != expected.len() {
        let mut missing: Vec<_> = expected.keys().filter(|k| !found.contains(k)).collect();
        missing.sort();
        return Err(format!("Missing observed UI claims {missing:?}"));
    }
    if branches.values().any(|n| *n != 0) {
        return Err("Missing or repeated branch stamps".into());
    }
    Ok(total)
}

pub fn guarded(words: &[&str], rows: &[String]) -> Check<usize> {
    let mut targets = HashMap::new();
    for row in rows {
        if !row.starts_with("ObservedCell48\t") && !row.starts_with("GuardedClaim48\t") {
            continue;
        }
        let parts: Vec<_> = row.split('\t').collect();
        let &[tag, kind, path, value] = parts.as_slice() else {
            return Err("Invalid guarded widget row".into());
        };
        let parent = if tag == "ObservedCell48" {
            if kind != "Dialog"
                || !path
                    .strip_suffix(']')
                    .and_then(|s| s.rsplit_once('['))
                    .is_some_and(|(_, v)| digits(v))
            {
                return Err(format!("Invalid observed window {path}"));
            }
            ""
        } else {
            if kind != "Control" || value.is_empty() {
                return Err(format!("Invalid guarded widget {path}"));
            }
            value
        };
        if targets
            .insert(key(path, kind), (path, parent, Vec::new()))
            .is_some()
        {
            return Err(format!("Repeated guarded widget {path}"));
        }
    }
    if targets.is_empty() {
        return Ok(0);
    }
    for (i, &word) in words.iter().enumerate() {
        if word.starts_with('"') {
            if let Some((_, _, positions)) = targets.get_mut(word) {
                positions.push(i)
            }
        }
    }
    for (k, &(path, parent, ref positions)) in &targets {
        let mut suffix = String::new();
        for axis in lex(path)?.windows(3) {
            if axis[0] == "[" && axis[2] == "]" && axis[1].strip_prefix('i').is_some_and(digits) {
                suffix.push_str(&format!(r#"+"_"+IntToString({})"#, axis[1]));
            }
        }
        for save in [true, false] {
            let code = if parent.is_empty() {
                format!("{k};if(UMSL47_Owns(k,false,{path})){{UMSL47_Widget(k,{path},false,{save});}}else{{UMSL47_Widget(k,0,false,{save});}}")
            } else {
                format!("{k}{suffix};if(UMSL48_OwnsChild(k,{path},{parent})){{UMSL_Widget(k,{path},{parent},true,{save});}}else{{UMSL_Widget(k,0,0,true,{save});}}")
            };
            let expected = lex(&code)?;
            if positions
                .iter()
                .filter(|&&i| words[i..].starts_with(&expected))
                .count()
                != 1
            {
                return Err(format!("Invalid guarded transfer {path} save={save}"));
            }
        }
    }
    Ok(targets.len())
}

// Compare every stamped coordinate, including constants, against the
// actual assignment. Swapping the two subscripts must not silently pass.
fn borrowed_claims<'a>(
    words: &[&str],
    expected: &'a HashMap<String, Vec<&str>>,
) -> Check<HashSet<&'a str>> {
    let mut found = HashSet::new();
    for (i, w) in words.windows(3).enumerate() {
        if w[0] != "UMSL47_Claim" {
            continue;
        }
        let Some((k, target)) = expected.get_key_value(w[2]) else {
            continue;
        };
        let Some(start) = i
            .checked_sub(target.len() + 1)
            .filter(|_| words[i - 1] == "=")
        else {
            return Err(format!("Unassigned worker claim {k}"));
        };
        let mut args = vec!["(", k.as_str()];
        for (n, &token) in target.iter().enumerate() {
            let v = words[start + n];
            if n > 0 && target[n - 1] == "[" {
                if !digits(v)
                    && !(v.starts_with(|c: char| c == '_' || c.is_alphabetic())
                        && v.chars().all(|c| c == '_' || c.is_alphanumeric()))
                {
                    return Err(format!("Computed worker slot {k}"));
                }
                args.extend(["+", "\"_\"", "+", "IntToString", "(", v, ")"]);
            } else if v != token || (n == 0 && start > 0 && words[start - 1] == ".") {
                return Err(format!("Incorrect worker claim target {k}"));
            }
        }
        args.extend([
            ",",
            "true",
            ",",
            "UMSL47_DialogControlLastCreated",
            "(",
            ")",
            ")",
            ";",
        ]);
        if !words[i + 1..].starts_with(&args) {
            return Err(format!("Incorrect worker claim coordinates {k}"));
        }
        found.insert(k.as_str());
    }
    Ok(found)
}

fn anonymous(
    words: &[&str],
    ends: &[usize],
    i: usize,
    target: &[&str],
    creator: &str,
) -> Check<()> {
    let left = boundary(words, i.saturating_sub(1));
    let statement = &words[left..i];
    let begin = left + target.len() + 3;
    if !statement.starts_with(target)
        || !statement[target.len()..].starts_with(&["=", "UMSL47_RegisterControl", "("])
        || begin + 9 > i
        || words[begin].strip_prefix("UMSX_").unwrap_or(words[begin]) != creator
        || words[begin + 1..begin + 6] != ["(", "DialogLastCreated", "(", ")", ","]
        || words[i - 3..i] != [")", ")", ";"]
        || ends[begin + 1] != i - 3
        || ends[begin - 1] != i - 2
    {
        return Err(format!(
            "Incorrect anonymous control capture for {}",
            target.concat()
        ));
    }
    Ok(())
}

pub fn factories(sources: &[String], factories: &Factories, rows: &[String]) -> Check<()> {
    let mut borrowed = HashMap::new();
    let mut replay = HashMap::new();
    let mut anonymous_paths = HashSet::new();
    let sites = sites(rows);
    for row in rows {
        if let Some(rest) = row.strip_prefix("BorrowedControl48\t") {
            let (path, k) = rest.split_once('\t').ok_or("Malformed borrowed control")?;
            if borrowed.insert(format!("\"{k}\""), lex(path)?).is_some() {
                return Err(format!("Duplicate borrowed control {path}"));
            }
        }
        if let Some(rest) = row.strip_prefix("AnonymousWidget48\t") {
            let path = rest.split('\t').next().unwrap_or_default();
            if !factories.values().any(|f| f.1 == path) {
                return Err("Anonymous control missing from UI factory manifest".into());
            }
            anonymous_paths.insert(path);
        }
    }
    for row in rows
        .iter()
        .filter_map(|r| r.strip_prefix("BorrowedReplay49\t"))
    {
        let cells: Vec<_> = row.split('\t').collect();
        let &[kind, path, owner] = cells.as_slice() else {
            return Err("Invalid borrowed replay row".into());
        };
        let k = key(path, kind);
        if kind != "Control"
            || !borrowed.contains_key(&k)
            || replay
                .insert(k, format!("UMSX_Scalar{}", binding_key(owner, "Dialog")))
                .is_some()
        {
            return Err(format!("Unbound replay claim {path}"));
        }
    }
    let mut expected = HashMap::new();
    for (k, info) in factories {
        let base = k.strip_suffix('"').ok_or("Malformed UI factory key")?;
        expected.insert(format!("{base}_\""), info);
    }
    let mut restored = HashSet::new();
    let mut seen = HashSet::new();
    let mut found = HashSet::new();
    for source in sources.iter().filter(|s| s.contains("UMSL47_Claim")) {
        let mut words = lex(source)?;
        let ends = endpoints(&words)?;
        exclude_replays(&mut words, &ends, &sites)?;
        if !borrowed.is_empty() {
            let mut outside = words.clone();
            if !replay.is_empty() {
                for (i, w) in words.windows(4).enumerate() {
                    if w[1..] != ["(", ")", "{"] || !replay.values().any(|name| name == w[0]) {
                        continue;
                    }
                    let stop = ends[i + 3];
                    let body = &words[i + 4..stop];
                    let assigned = borrowed_claims(body, &borrowed)?;
                    let required: HashSet<_> = replay
                        .iter()
                        .filter_map(|(k, f)| (f == w[0]).then_some(k.as_str()))
                        .collect();
                    if assigned != required
                        || !assigned.is_disjoint(&restored)
                        || assigned
                            .iter()
                            .any(|k| body.iter().filter(|v| *v == k).count() != 1)
                    {
                        return Err(format!("Wrong borrowed slot in {}", w[0]));
                    }
                    restored.extend(assigned);
                    outside[i..stop].fill("");
                }
            }
            seen.extend(borrowed_claims(&outside, &borrowed)?);
        }
        for (i, w) in words.windows(7).enumerate() {
            if w[0] != "UMSL47_Claim" {
                continue;
            }
            let Some((k, (kind, path, creator))) = expected.get_key_value(w[2]) else {
                continue;
            };
            let slot = w[6];
            let literal = path.replace("[i0]", &format!("[{slot}]"));
            let target = lex(&literal)?;
            let mut args = vec![
                "(",
                w[2],
                "+",
                "IntToString",
                "(",
                slot,
                ")",
                ",",
                if kind == "Control" { "true" } else { "false" },
                ",",
            ];
            args.extend_from_slice(&target);
            args.extend([")", ";"]);
            if !words[i + 1..].starts_with(&args) || !found.insert(k) {
                return Err(format!("Incorrect UI slot claim {k}"));
            }
            if anonymous_paths.contains(path.as_str()) {
                anonymous(&words, &ends, i, &target, creator)?
            }
        }
    }
    if restored.len() != replay.len() {
        return Err("Missing borrowed UI replay claim".into());
    }
    if seen.len() != borrowed.len() {
        return Err("Missing borrowed UI ownership claim".into());
    }
    if found.len() != expected.len() {
        return Err("Missing or repeated source UI ownership claim".into());
    }
    Ok(())
}
