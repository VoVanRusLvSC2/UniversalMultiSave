//! Find native helper stacks that remain reachable after committed edits.
//! A site can be removed only when its whole expression was replaced.
use crate::effects::Range;
use std::collections::{HashMap, HashSet};

pub type Site = (usize, usize, isize, String);
pub type Finding = (&'static str, usize, String, &'static str);

pub fn residual(
    functions: &[String],
    sites: &[Site],
    references: HashSet<String>,
    incomplete: bool,
    patches: &[Range],
    converted: &HashSet<String>,
) -> Result<Vec<Finding>, String> {
    let helpers: HashSet<_> = functions
        .iter()
        .filter(|n| n.starts_with("gf_"))
        .map(String::as_str)
        .collect();
    if helpers.is_empty() {
        return Ok(vec![]);
    }
    if patches.iter().any(|&(a, b)| b < a) || patches.windows(2).any(|p| p[0].1 > p[1].0) {
        return Err("invalid or overlapping helper replacement spans".into());
    }
    let mut roots: HashSet<_> = helpers
        .iter()
        .copied()
        .filter(|&n| incomplete || references.contains(n))
        .collect();
    let mut calls: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut order = vec![];
    for (a, b, owner, callee) in sites {
        let caller = if *owner >= 0 {
            let f = functions
                .get(*owner as usize)
                .ok_or("invalid Recovery helper owner")?;
            helpers.get(f.as_str()).copied()
        } else {
            None
        };
        if let Some(name) = caller.filter(|_| callee == "Wait") {
            let n = counts.entry(name).or_default();
            if *n == 0 {
                order.push(name);
            }
            *n += 1;
        }
        let Some(&target) = helpers.get(callee.as_str()) else {
            continue;
        };
        let pos = patches.partition_point(|(start, _)| start <= a);
        if pos > 0 && *b <= patches[pos - 1].1 {
            continue;
        }
        if let Some(caller) = caller {
            calls.entry(caller).or_default().push(target);
        } else {
            roots.insert(target);
        }
    }
    let mut pending: Vec<_> = roots.iter().copied().collect();
    while let Some(caller) = pending.pop() {
        for &target in calls.get(caller).into_iter().flatten() {
            if roots.insert(target) {
                pending.push(target);
            }
        }
    }
    let mut findings = vec![];
    for name in order {
        if roots.contains(name) {
            findings.push((
                "NativeWait",
                counts[name],
                name.to_owned(),
                "function call stack",
            ));
        } else if !converted.contains(name) {
            findings.push((
                "UnusedHelper",
                counts[name],
                name.to_owned(),
                "no surviving entry",
            ));
        }
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_full_replacement_eliminates_native_reachability() {
        let functions = ["gt_Start", "gf_A", "gf_B"].map(String::from);
        let sites = [
            (1, 9, 0, "gf_A".into()),
            (20, 25, 1, "gf_B".into()),
            (30, 36, 2, "gf_A".into()),
            (39, 42, 2, "Wait".into()),
        ];
        let converted = HashSet::from(["gf_B".to_owned()]);
        let check = |patch: Range, refs: HashSet<String>, bad: bool| {
            residual(&functions, &sites, refs, bad, &[patch], &converted).unwrap()
        };
        assert!(check((1, 9), HashSet::new(), false).is_empty());
        assert_eq!(check((1, 8), HashSet::new(), false)[0].0, "NativeWait");
        assert_eq!(check((1, 9), HashSet::new(), true)[0].0, "NativeWait");
        assert_eq!(
            check((1, 9), HashSet::from(["gf_A".into()]), false)[0].2,
            "gf_B"
        );
    }
}
