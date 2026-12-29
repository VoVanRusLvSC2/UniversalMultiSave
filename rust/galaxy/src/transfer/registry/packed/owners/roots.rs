//! Startup-only creation is safe only while the same trigger bindings and
//! imported call signatures survive lowering into the packed script.
use super::super::{calls::endpoints, workers::rows_of};
use crate::{
    packed::Words,
    transfer::{pair_history::valid_axis, Names},
};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

type Check<T> = Result<T, String>;

fn names<'a>(data: &'a Value, field: &str) -> Check<HashSet<&'a str>> {
    let mut result = HashSet::new();
    for item in data[field]
        .as_array()
        .ok_or("Missing dialog creation roots")?
    {
        let name = item.as_str().ok_or("Invalid dialog creation root")?;
        if !result.insert(name) {
            return Err("Duplicate dialog startup binding".into());
        }
    }
    Ok(result)
}

fn handlers(words: Words, ends: &[usize], data: &Value) -> Check<()> {
    let callbacks = names(data, "callbacks")?;
    let events = names(data, "events")?;
    let creators = names(data, "creators")?;
    let mut bindings = HashMap::new();
    let mut functions = HashSet::new();
    for pair in data["bindings"]
        .as_array()
        .ok_or("Missing startup bindings")?
    {
        let (handle, callback) = serde_json::from_value::<(String, String)>(pair.clone())
            .map_err(|_| "Invalid startup binding")?;
        if !callbacks.contains(callback.as_str())
            || !functions.insert(callback.clone())
            || bindings.insert(handle, callback).is_some()
        {
            return Err("Invalid or duplicate dialog startup binding".into());
        }
    }
    if events.is_empty()
        || creators.is_empty()
        || !creators.is_subset(&callbacks)
        || !events.iter().all(|id| bindings.contains_key(*id))
    {
        return Err("Incomplete dialog creation roots".into());
    }
    let mut assignments = HashSet::new();
    let mut actual = HashSet::new();
    let mut definitions = HashSet::new();
    for (i, &word) in words.iter().enumerate() {
        let next = &words[i + 1..];
        if i > 0
            && callbacks.contains(word)
            && next.first() == Some(&"(")
            && matches!(words[i - 1], "void" | "bool" | "int" | "fixed")
        {
            let end = ends[i + 1];
            if words.get(end + 1) == Some(&"{") {
                if functions.contains(word)
                    && (words[i - 1] != "bool"
                        || !matches!(&words[i+2..end],["bool",left,",","bool",right] if valid_axis(left)&&valid_axis(right)&&left!=right))
                {
                    return Err(format!("Invalid startup callback type {word}"));
                }
                if !definitions.insert(word) {
                    return Err(format!("Duplicate startup callback {word}"));
                }
            }
        }
        // Never allow an extra event to sneak past via a parenthesized handle.
        if word.starts_with("TriggerAddEvent") && next.first() == Some(&"(") {
            let mut first = i + 2;
            while words.get(first) == Some(&"(") {
                first += 1;
            }
            if let Some(&id) = words.get(first).filter(|id| bindings.contains_key(**id)) {
                if word != "TriggerAddEventMapInit"
                    || first != i + 2
                    || words.get(first + 1) != Some(&")")
                    || !actual.insert(id)
                {
                    return Err(format!("Unexpected startup listener {id}"));
                }
            }
        }
        let Some(callback) = bindings.get(word) else {
            continue;
        };
        if next.first() == Some(&"=") {
            let literal = format!("\"{callback}\"");
            if !next.starts_with(&["=", "TriggerCreate", "(", &literal, ")", ";"])
                || !assignments.insert(word)
            {
                return Err(format!("Reassigned startup trigger {word}"));
            }
        }
    }
    if actual != events || assignments.len() != bindings.len() || definitions != callbacks {
        return Err("Missing startup listener or callback".into());
    }
    Ok(())
}

fn imports(words: Words, ends: &[usize], data: &Value) -> Check<()> {
    let bad = "Invalid imported control cursor proof";
    let mut arities = HashMap::new();
    for row in data["imports"].as_array().ok_or(bad)? {
        let (name, provider, arity) =
            serde_json::from_value::<(String, String, usize)>(row.clone()).map_err(|_| bad)?;
        if name.is_empty() || provider.is_empty() || arities.insert(name, arity).is_some() {
            return Err(bad.into());
        }
    }
    if arities.is_empty() {
        return Err(bad.into());
    }
    let mut seen = HashSet::new();
    for (i, &word) in words.iter().enumerate() {
        let Some(&arity) = arities.get(word) else {
            continue;
        };
        if words.get(i + 1) != Some(&"(") {
            return Err(format!("Escaped cursor dependency {word}"));
        }
        let end = ends[i + 1];
        let mut count = 0;
        let mut j = i + 2;
        let mut empty = true;
        while j < end {
            if words[j] == "," {
                if empty {
                    return Err(format!("Empty cursor argument {word}"));
                }
                empty = true;
                count += 1;
            } else {
                empty = false;
            }
            j = ends[j].max(j) + 1;
        }
        if (empty && end != i + 2)
            || count + usize::from(!empty) != arity
            || words.get(end + 1) == Some(&"{")
        {
            return Err(format!("Changed imported cursor signature {word}"));
        }
        seen.insert(word);
    }
    if seen.len() != arities.len() {
        return Err("Missing imported control cursor call".into());
    }
    Ok(())
}

fn proof(rows: &[String], tag: &str) -> Check<Option<Value>> {
    let mut matches = rows.iter().filter_map(|s| s.strip_prefix(tag));
    let Some(record) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some() {
        return Err(format!("Duplicate dialog proof {tag}"));
    }
    serde_json::from_str(record)
        .map(Some)
        .map_err(|e| format!("Invalid dialog proof {tag}: {e}"))
}

pub fn verify(words: Words, rows: &[String]) -> Check<Names> {
    let imported = proof(rows, "CursorImports50\t")?;
    let roots = proof(rows, "DialogRoots49\t")?;
    let entries = rows_of::<4>(rows, "CursorStartup49")?;
    if imported.is_none() && roots.is_none() && entries.is_empty() {
        return Ok(Names::new());
    }
    let ends = endpoints(words)?;
    if let Some(data) = imported {
        handlers(words, &ends, &data)?;
        imports(words, &ends, &data)?;
    }
    if entries.is_empty() && roots.is_none() {
        return Ok(Names::new());
    }
    let data = roots
        .filter(|_| !entries.is_empty())
        .ok_or("Incomplete dialog creation proof")?;
    handlers(words, &ends, &data)?;
    let mut guards = HashMap::new();
    for [role, path, parent] in rows_of::<3>(rows, "CursorGuard49")? {
        if role != "Control" || guards.insert(path, parent).is_some() {
            return Err(format!("Invalid cursor guard {path}"));
        }
    }
    let mut dependencies = HashMap::new();
    for [_, path, call, provider, _] in rows_of::<5>(rows, "CursorDependency49")? {
        if !matches!(provider, "ambiguous" | "unresolved") {
            dependencies
                .entry(path)
                .or_insert_with(HashSet::new)
                .insert(call);
        }
    }
    let mut result = Names::new();
    for [role, child, parent, calls] in entries {
        let required = calls.split(',').collect::<HashSet<_>>();
        if role != "Control"
            || guards.get(child) != Some(&parent)
            || required.contains("")
            || dependencies.get(child) != Some(&required)
            || !result.insert(child.into())
        {
            return Err(format!("Incomplete startup cursor dependencies {child}"));
        }
    }
    let owners = rows_of::<3>(rows, "CursorOwner49")?
        .into_iter()
        .map(|r| r[1])
        .collect::<HashSet<_>>();
    result.retain(|p| owners.contains(p.as_str()));
    Ok(result)
}
