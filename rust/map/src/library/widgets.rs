//! Resolve external UI ownership as a family. A retired parent retires
//! every child, including controls created through an alias of that parent.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
pub type Origin = (String, String, String);
pub type Retirement = (String, String, usize, String);
pub type Names = HashSet<String>;
pub type ByName = BTreeMap<String, String>;

pub fn persistent(
    owners: Vec<Origin>,
    registered: Vec<String>,
    invalid: Names,
    destroyed: Names,
) -> ByName {
    let mut counts = HashMap::<_, usize>::new();
    for field in registered {
        *counts.entry(field).or_default() += 1;
    }
    let mut origins = BTreeMap::<_, Vec<_>>::new();
    for (name, kind, parent) in owners {
        origins.entry(name).or_default().push((kind, parent));
    }
    origins.retain(|name, sites| {
        !invalid.contains(name)
            && !invalid.contains(name.split('.').next().unwrap())
            && !name.contains('?')
            && counts.get(name) == Some(&sites.len())
            && sites.iter().all(|(_, p)| !p.contains('?'))
    });
    let dialogs: HashMap<_, _> = origins
        .iter()
        .filter(|(_, sites)| {
            sites
                .iter()
                .all(|(k, p)| k == "Dialog" && p.starts_with('#'))
        })
        .collect();
    let mut retired = HashSet::new();
    for name in &destroyed {
        let Some(sites) = dialogs.get(name) else {
            return ByName::new();
        };
        retired.extend(sites.iter().map(|(_, p)| p));
    }
    let mut result = ByName::new();
    for (name, sites) in dialogs {
        if sites.iter().all(|(_, p)| !retired.contains(p)) {
            result.insert(name.clone(), "Dialog".into());
        }
    }
    for (name, sites) in &origins {
        if sites.iter().all(|(k, p)| {
            k == "Control"
                && (result.get(p).is_some_and(|s| s == "Dialog")
                    || p.starts_with('#') && !retired.contains(p))
        }) {
            result.insert(name.clone(), "Control".into());
        }
    }
    result
}

/// Recovery offsets refer to the header, one synthetic newline and the
/// implementation, in Unicode scalars. Never report a stale source position.
pub fn reasons(
    owners: Vec<Origin>,
    mut drops: Vec<Retirement>,
    header: &str,
    body: &str,
    library: &str,
) -> ByName {
    let mut parents = BTreeMap::<_, BTreeSet<_>>::new();
    let mut aliases = BTreeMap::<_, BTreeSet<_>>::new();
    for (name, kind, parent) in &owners {
        if parent == "?" {
            continue;
        }
        parents.entry(name).or_default().insert(parent);
        if kind == "Dialog" && parent.starts_with('#') {
            aliases.entry(parent).or_default().insert(name);
        }
    }
    drops.sort_by_key(|r| r.2);
    let mut locations = BTreeMap::<_, Vec<_>>::new();
    let head = header.chars().count();
    let text = format!("{header}\n{body}");
    let mut scan = text.chars();
    let (mut pos, mut line) = (0, 1);
    let body_start = header.bytes().filter(|&b| b == b'\n').count() + 1;
    for (target, action, offset, function) in drops {
        if !matches!(action.as_str(), "DialogDestroy" | "DialogControlDestroy")
            || target.contains('?')
        {
            continue;
        }
        for ch in scan.by_ref().take(offset - pos) {
            if ch == '\n' {
                line += 1;
            }
        }
        pos = offset;
        if !scan.as_str().starts_with(&action) {
            continue;
        }
        let (suffix, number) = if offset < head {
            ("_h", line)
        } else {
            ("", line - body_start)
        };
        locations.entry(target).or_default().push(format!(
            "{action} in {function} ({library}{suffix}.galaxy:{number})"
        ));
    }
    let mut out = ByName::new();
    for (&name, ps) in &parents {
        let mut targets = BTreeSet::from([name]);
        for &parent in ps {
            targets.insert(parent);
            targets.extend(aliases.get(parent).into_iter().flatten().copied());
            for origin in parents.get(parent).into_iter().flatten() {
                targets.extend(aliases.get(origin).into_iter().flatten().copied());
            }
        }
        let notes: Vec<_> = targets
            .into_iter()
            .filter_map(|t| {
                locations
                    .get(t)
                    .map(|rows| format!("{t} via {}", rows.join(", ")))
            })
            .collect();
        if !notes.is_empty() {
            out.insert(
                name.clone(),
                format!("External UI lifetime can end. {}", notes.join(" / ")),
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aliases_cannot_hide_retirement() {
        let owners = vec![
            ("a".into(), "Dialog".into(), "#1".into()),
            ("b".into(), "Dialog".into(), "#1".into()),
            ("c".into(), "Control".into(), "b".into()),
        ];
        let sites = vec!["a".into(), "b".into(), "c".into()];
        assert!(persistent(
            owners.clone(),
            sites,
            Names::new(),
            Names::from(["a".into()])
        )
        .is_empty());
        let notes = reasons(
            owners,
            vec![("a".into(), "DialogDestroy".into(), 5, "Exit".into())],
            "💎",
            "//\nDialogDestroy(a);",
            "A",
        );
        assert!(notes["c"].contains("a via DialogDestroy in Exit (A.galaxy:2)"));
    }
}
