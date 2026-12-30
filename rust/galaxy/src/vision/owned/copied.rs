//! A recursive helper can survive in the include and also be compiled into
//! its own worker. Accept only the same, directly adjacent slot handoff.
use super::{Field, Index, Kind, Trace};
use std::ops::Range;

#[derive(PartialEq)]
struct Pair {
    player: String,
    region: String,
    group: String,
    id: String,
}

pub(super) struct Origin {
    worker: usize,
    helper: String,
    original: Pair,
    frame: Pair,
}

fn body(index: &Index<'_>, ty: &str, name: &str) -> Option<Range<usize>> {
    let mut declarations = index.tree.items.iter().enumerate().filter(|(at, t)| {
        t.text == name && *at > 0 && index.matches(*at - 1, &[ty, name, "(", ")", "{"])
    });
    let start = declarations.next()?.0 + 3;
    declarations
        .next()
        .is_none()
        .then(|| start + 1..index.tree.closes[start])
}

fn unique(mut range: Range<usize>, check: impl Fn(usize) -> bool) -> Option<usize> {
    let i = range.find(|&i| check(i))?;
    (!range.any(check)).then_some(i)
}

fn pair(index: &Index<'_>, range: Range<usize>, root: &str) -> Option<Pair> {
    let mut uses = range.clone().filter(|&i| index.at(i) == root);
    let first = uses.next()?;
    let second = uses.next()?;
    let player = index.at(first + 2);
    let region = index.at(first + 10);
    if uses.next().is_some()
        || first < range.start + 2
        || second != first + 13
        || !index.matches(
            first - 2,
            &[
                "VisRevealerDestroy",
                "(",
                root,
                "[",
                player,
                "]",
                ")",
                ";",
                "VisRevealerCreate",
                "(",
                player,
                ",",
                region,
                ")",
                ";",
                root,
                "[",
                player,
                "]",
                "=",
                "VisRevealerLastCreated",
                "(",
                ")",
                ";",
            ],
        )
    {
        return None;
    }
    let init = unique(range.start..first, |i| {
        index.matches(i, &[region, "=", "RegionFromId", "("])
    })?;
    let id = index.at(init + 4);
    if index.tree.items.get(init + 4)?.kind != Kind::Number || !index.matches(init + 5, &[")", ";"])
    {
        return None;
    }
    // Both cursors must walk the same group, not just use similarly named
    // integers. A later assignment can invalidate either value.
    let step = unique(init + 7..first, |i| {
        index.matches(i, &[player, "=", "PlayerGroupNextPlayer", "("])
    })?;
    let group = index.at(step + 4);
    let start = unique(init + 7..step, |i| {
        index.matches(i, &[group, "=", "PlayerGroupActive", "(", ")", ";"])
    })?;
    if !index.matches(step + 5, &[",", player, ")", ";"])
        || !index.matches(start + 6, &[player, "=", "-", "1", ";"])
        || (init + 7..first).any(|i| index.at(i) == region && index.at(i + 1) == "=")
        || (step + 9..first).any(|i| {
            index.at(i) == player && matches!(index.at(i + 1), "=" | "+=" | "-=" | "++" | "--")
        })
    {
        return None;
    }
    Some(Pair {
        player: player.into(),
        region: region.into(),
        group: group.into(),
        id: id.into(),
    })
}

// The worker renames locals by declaration ordinal. Array locals occupy a
// single slot, regardless of the number of tokens in the dimension.
fn frame(index: &Index<'_>, mut start: usize, pair: &Pair) -> Option<Pair> {
    let mut player = None;
    let mut region = None;
    let mut group = None;
    for ordinal in 0.. {
        let ty = index.tree.items.get(start)?;
        if ty.kind != Kind::Name {
            return None;
        }
        let mut name = start + 1;
        while index.at(name) == "[" {
            name = index.tree.closes[name] + 1;
        }
        if index.tree.items.get(name)?.kind != Kind::Name || index.at(name + 1) != ";" {
            return None;
        }
        if name == start + 1 && ty.text == "int" && index.at(name) == pair.player {
            player = Some(format!("uwFrame1v{ordinal}"));
        }
        if name == start + 1 && ty.text == "region" && index.at(name) == pair.region {
            region = Some(format!("uwFrame1v{ordinal}"));
        }
        if name == start + 1 && ty.text == "playergroup" && index.at(name) == pair.group {
            group = Some(format!("uwFrame1v{ordinal}"));
        }
        if player.is_some() && region.is_some() && group.is_some() {
            return Some(Pair {
                player: player?,
                region: region?,
                group: group?,
                id: pair.id.clone(),
            });
        }
        start = name + 2;
    }
    None
}

pub(super) fn origins(
    index: &Index<'_>,
    field: &Field,
    entries: &[(usize, String)],
) -> Vec<Origin> {
    let Some(root) = field.path.strip_suffix("[i0]") else {
        return vec![];
    };
    if entries.is_empty() {
        return vec![];
    }
    let mut candidates = std::collections::HashSet::new();
    let mut function = "";
    for (i, t) in index.tree.items.iter().enumerate() {
        if t.text == "void" && index.matches(i + 2, &["(", ")", "{"]) {
            function = index.at(i + 1);
        }
        if t.text == root {
            candidates.insert(function);
        }
    }
    entries
        .iter()
        .filter_map(|(worker, helper)| {
            if !candidates.contains(helper.as_str()) {
                return None;
            }
            if entries
                .iter()
                .filter(|(w, h)| w == worker || h == helper)
                .count()
                != 1
            {
                return None;
            }
            let range = body(index, "void", helper)?;
            let original = pair(index, range.clone(), root)?;
            let frame = frame(index, range.start, &original)?;
            Some(Origin {
                worker: *worker,
                helper: helper.clone(),
                original,
                frame,
            })
        })
        .collect()
}

pub(super) fn matches(
    index: &Index<'_>,
    field: &Field,
    old: &Trace,
    new: &Trace,
    origins: &[Origin],
) -> bool {
    if new.guards != old.guards
        || new.creates != old.creates + 1
        || new.destroys != old.destroys + 1
    {
        return false;
    }
    let Some(root) = field.path.strip_suffix("[i0]") else {
        return false;
    };
    origins
        .iter()
        .filter_map(|entry| {
            let original = body(index, "void", &entry.helper)?;
            let worker = body(index, "bool", &format!("UMSW_Run{}", entry.worker))?;
            if pair(index, original, root)? != entry.original
                || pair(index, worker.clone(), root)? != entry.frame
            {
                return None;
            }
            let id = entry.worker.to_string();
            unique(worker.clone(), |i| {
                index.matches(i, &["uwSlot", "=", "UMSW_Claim", "(", &id, ")", ";"])
            })?;
            unique(worker.clone(), |i| {
                index.matches(i, &["region", &entry.frame.region, ";"])
            })?;
            unique(worker.clone(), |i| {
                index.matches(i, &["playergroup", &entry.frame.group, ";"])
            })?;
            unique(worker, |i| {
                index.matches(i, &["int", &entry.frame.player, ";"])
            })
        })
        .count()
        == 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vision::owned::discover_with_entries;

    #[test]
    fn only_a_registered_copy_of_the_same_helper_can_add_a_pair() {
        let fields = [Field {
            path: "lights[i0]".into(),
            kind: "revealer".into(),
            axes: vec![("i0".into(), "8".into())],
        }];
        let body = |p: &str, r: &str, g: &str| {
            format!(
                "int {p}; unit[8] squad; region {r}; playergroup {g};
                    {r}=RegionFromId(23); {g}=PlayerGroupActive(); {p}=-1;
                    {p}=PlayerGroupNextPlayer({g},{p});
                    VisRevealerDestroy(lights[{p}]);
                    VisRevealerCreate({p},{r});
                    lights[{p}]=VisRevealerLastCreated();"
            )
        };
        let script = body("player", "area", "group");
        let source = format!("revealer[8] lights; void Open(){{{script}}}");
        let frame = body("uwFrame1v0", "uwFrame1v2", "uwFrame1v3");
        let worker =
            format!("bool UMSW_Run17(){{int uwSlot; uwSlot=UMSW_Claim(17); {frame} return true;}}");
        let verify = |job: &str, entries: &[(usize, String)]| {
            discover_with_entries(&source, &[&source, job], &fields, &[], entries)
        };
        let owners = [(17, "Open".into())];
        assert_eq!(verify(&worker, &owners)[0].1, 2);
        assert!(verify(&worker, &[]).is_empty());
        assert!(verify(&worker, &[(18, "Open".into())]).is_empty());
        for bad in [
            worker.replace("UMSW_Claim(17)", "UMSW_Claim(18)"),
            worker.replace("Id(23)", "Id(24)"),
            worker.replace("uwFrame1v2", "uwFrame1v3"),
            worker.replace("VisRevealerCreate(", "Wait(); VisRevealerCreate("),
            worker.replace("VisRevealerCreate(uwFrame1v0,", "VisRevealerCreate(other,"),
            format!("{worker}{worker}"),
        ] {
            assert!(verify(&bad, &owners).is_empty());
        }
    }
}
