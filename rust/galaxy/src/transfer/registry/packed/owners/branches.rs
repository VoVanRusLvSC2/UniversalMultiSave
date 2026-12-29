//! Independently derive interleaved factory repairs from the delivered rows.
//! Only a complete, unique token sequence may be excluded from scalar checks.
use super::{endpoints, lex};
use crate::transfer::art::{self, Builders, Run};
use std::collections::{BTreeMap, HashMap, HashSet};

pub fn verify(words: &[&str], rows: &[String]) -> Result<HashSet<usize>, String> {
    let mut groups: BTreeMap<&str, Vec<Run>> = BTreeMap::new();
    let mut owners = HashMap::new();
    let mut seen = HashSet::new();
    let mut built = Builders::new();
    let mut supported = HashSet::new();
    let error = "Invalid ordered branch manifest";
    for row in rows {
        if !row.starts_with("Branch")
            && !row.starts_with("BuilderControl49\t")
            && !row.starts_with("Supported\tControl\t")
        {
            continue;
        }
        let parts: Vec<_> = row.split('\t').collect();
        match parts.as_slice() {
            ["BranchOwner49", "Control", path, _, helper, count, ..] => {
                let size = count.parse::<usize>().map_err(|_| error)?;
                if owners.insert(*path, (*helper, size)).is_some() {
                    return Err(error.into());
                }
            }
            ["BranchRun49", helper, callback, start, count, paths @ ..] => {
                let lo = start.parse::<usize>().map_err(|_| error)?;
                let len = count.parse::<usize>().map_err(|_| error)?;
                if helper.is_empty()
                    || callback.is_empty()
                    || len == 0
                    || paths.len() < 2
                    || !start
                        .bytes()
                        .chain(count.bytes())
                        .all(|b| b.is_ascii_digit())
                    || lo.checked_add(len).is_none_or(|n| n > i32::MAX as usize)
                    || paths.iter().any(|p| !seen.insert(*p))
                {
                    return Err(error.into());
                }
                groups.entry(helper).or_default().push((
                    lo,
                    len,
                    paths.iter().map(|p| p.to_string()).collect(),
                ));
            }
            ["BuilderControl49", "Control", child, parent, native, "Raw48", _] => {
                if built
                    .insert(child.to_string(), (native.to_string(), parent.to_string()))
                    .is_some()
                {
                    return Err(format!("Duplicate raw slot {child}"));
                }
            }
            ["Supported", "Control", path, ..] => {
                supported.insert(*path);
            }
            ["BranchRun49" | "BranchOwner49", ..] => return Err(error.into()),
            _ => {}
        }
    }
    supported.retain(|p| owners.contains_key(p));
    if supported != seen {
        return Err("Unverified branch order claim".into());
    }
    let mut covered = HashSet::new();
    if groups.is_empty() {
        return Ok(covered);
    }
    let mut bodies = words
        .windows(4)
        .enumerate()
        .filter_map(|(i, w)| (w == ["UMS_AutoPrepareFields", "(", ")", "{"]).then_some(i + 3));
    let open = bodies.next().ok_or("Missing branch prepare pass")?;
    if bodies.next().is_some() {
        return Err("Missing branch prepare pass".into());
    }
    let ends = endpoints(words)?;
    let body = &words[open + 1..ends[open]];
    for (helper, runs) in groups {
        let total = runs
            .iter()
            .try_fold(0usize, |sum, (_, n, _)| sum.checked_add(*n))
            .ok_or(error)?;
        let members: HashSet<_> = runs
            .iter()
            .flat_map(|(_, _, paths)| paths.iter().map(String::as_str))
            .collect();
        let declared: HashSet<_> = owners
            .iter()
            .filter_map(|(path, (f, _))| (*f == helper).then_some(*path))
            .collect();
        let first = &runs[0].2[0];
        let bad = "Incomplete ordered branch family";
        let parent = &built.get(first).ok_or(bad)?.1;
        if declared != members
            || members
                .iter()
                .any(|p| owners[p].1 != total || built.get(*p).is_none_or(|b| &b.1 != parent))
        {
            return Err(bad.into());
        }
        let block = art::repairs(
            std::slice::from_ref(first),
            std::slice::from_ref(&runs),
            &built,
        )?;
        let source = block.get(first).ok_or(bad)?.join("\n");
        let expected = lex(&source)?;
        let mut matches = body
            .windows(expected.len())
            .enumerate()
            .filter_map(|(i, w)| (w == expected.as_slice()).then_some(open + 1 + i));
        let fail = "Missing or reordered branch replay";
        let start = matches.next().ok_or(fail)?;
        if matches.next().is_some() || (start..start + expected.len()).any(|i| !covered.insert(i)) {
            return Err(fail.into());
        }
    }
    Ok(covered)
}
