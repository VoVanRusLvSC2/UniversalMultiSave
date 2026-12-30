//! Pair one window with the image immediately published after it.
//! Recovery establishes ownership, and exact adjacent assignments rule
//! out re-evaluating an index or advancing the last-created cursor.
use super::{art_order, selectors::shape, Routes};
use crate::{keys::binding_key, tokens, Kind};
use std::collections::{BTreeMap, HashMap, HashSet};

pub type Plans = BTreeMap<String, (String, usize)>;
pub type Sites = HashMap<String, (String, usize, usize)>;
pub type Getters = Vec<(String, String, usize)>;

pub fn valid_axis(axis: &str) -> bool {
    let mut scan = tokens(axis);
    matches!(scan.next(),Some(Ok(t)) if t.kind==Kind::Name && t.text==axis) && scan.next().is_none()
}
pub fn publication(path: &str, axis: &str) -> String {
    let base = binding_key(path, "Dialog");
    let suffix = if axis.is_empty() {
        String::new()
    } else {
        format!(r#"+"_"+IntToString({axis})"#)
    };
    let target = path.replace("[i0]", &format!("[{axis}]"));
    format!(r#"UMSF50_Publish("{base}"{suffix},{target},"#)
}

pub fn sites(
    source: &str,
    pairs: Routes,
    getters: Getters,
    calls: HashMap<usize, usize>,
    occupied: HashSet<usize>,
) -> Result<Sites, String> {
    let mut positions = HashMap::new();
    for (field, role, start) in getters {
        positions
            .entry((field, role))
            .and_modify(|at| *at = None)
            .or_insert(Some(start));
    }
    let stream = tokens(source)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut out = Sites::new();
    let getter = |path: &str, role: &str| {
        positions
            .get(&(shape(path), role.into()))
            .copied()
            .flatten()
    };
    let token = |at| stream.binary_search_by_key(&at, |t| t.start).ok();
    for (path, child) in pairs {
        let (Some(start), Some(image)) = (getter(&path, "Dialog"), getter(&child, "Control"))
        else {
            continue;
        };
        let (Some(&end), Some(pos), Some(tail)) = (calls.get(&start), token(start), token(image))
        else {
            continue;
        };
        if occupied.contains(&start) || stream.get(pos + 2).is_none_or(|t| t.end != end) {
            continue;
        }
        let Some(begin) = pos.checked_sub(tokens(&path).count() + 1) else {
            continue;
        };
        let Some(actual) = stream.get(begin..tail + 4) else {
            continue;
        };
        let lhs = &stream[begin..pos - 1];
        let axis = if path.contains("[i0]") {
            let Some(name) = lhs.windows(2).find(|w| w[0].text == "[").map(|w| &w[1]) else {
                continue;
            };
            if name.kind != Kind::Name {
                continue;
            }
            name.text
        } else {
            ""
        };
        let target = path.replace("[i0]", &format!("[{axis}]"));
        let field = child.replace("[i0]", &format!("[{axis}]"));
        let expected = format!("{target}=DialogLastCreated();{field}=DialogControlLastCreated();");
        if tokens(&expected)
            .map(|t| t.map(|v| v.text).unwrap_or_default())
            .eq(actual.iter().map(|t| t.text))
        {
            out.insert(path, (axis.to_string(), start, end));
        }
    }
    Ok(out)
}

pub fn render(plans: Plans) -> Result<Vec<String>, String> {
    render_with(plans, art_order::Children::new())
}

/// All constructors share the same engine z-order. Separate journals could
/// reverse equal-priority windows on replay even with correct local order.
pub fn render_with(plans: Plans, mut children: art_order::Children) -> Result<Vec<String>, String> {
    let mut members = children
        .keys()
        .map(|path| (path.clone(), binding_key(path, "Dialog"), None))
        .collect::<Vec<art_order::Member>>();
    let mut releases = Vec::new();
    for (path, (child, n)) in plans {
        let indexed = path.contains("[i0]");
        if indexed != child.contains("[i0]")
            || !(1..=64).contains(&n)
            || members.len() + n > 64
            || (!indexed && n != 1)
        {
            return Err(format!("Invalid pair history extent {path}"));
        }
        let base = binding_key(&path, "Dialog");
        let control = binding_key(&child, "Control");
        for slot in 0..n {
            let (axis, suffix) = if indexed {
                (slot.to_string(), format!("_{slot}"))
            } else {
                (String::new(), String::new())
            };
            let panel = path.replace("[i0]", &format!("[{axis}]"));
            let image = child.replace("[i0]", &format!("[{axis}]"));
            let key = format!("{base}{suffix}");
            let image_key = format!("{control}{suffix}");
            releases.push(
                galaxy!("RetireImagePair50")
                    .replace("@key", &key)
                    .replace("@image", &image_key)
                    .replace("@child", &image)
                    .replace("@owner", &panel)
                    .replace("\r\n", "\n"),
            );
            if children.contains_key(&panel) {
                return Err(format!("Duplicate dialog generation owner {panel}"));
            }
            children.insert(
                panel.clone(),
                vec![(image, "c_triggerControlTypeImage".into(), image_key)],
            );
            members.push((panel, key, Some(format!("UMSX_UI{base}({axis})"))));
        }
    }
    releases.extend(art_order::family(&members, &children)?);
    Ok(releases)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interleaved_images_windows_and_art_have_one_dispatcher() {
        let plans = Plans::from([("seats[i0].box".into(), ("seats[i0].image".into(), 2))]);
        let groups = art_order::Children::from([
            ("screen.art".into(), vec![]),
            (
                "screen.menu".into(),
                vec![(
                    "screen.button".into(),
                    "c_triggerControlTypeButton".into(),
                    "buttonKey".into(),
                )],
            ),
        ]);
        let code = render_with(plans.clone(), groups.clone())
            .unwrap()
            .join("\n");
        assert_eq!(code.matches("bool UMSF50_FamilyHistory(").count(), 1);
        assert_eq!(code.matches("bool UMSF49_ArtOrder(").count(), 1);
        assert_eq!(code.matches("bool UMSF49_ArtTrim").count(), 4);
        for path in ["seats[0].box", "seats[1].box", "screen.menu", "screen.art"] {
            assert!(code.contains(&format!("old={path}; if (old>0) {{ UMSF50_Keep(key); }}")));
        }
        let mut overlapping = groups;
        overlapping.insert("seats[1].box".into(), vec![]);
        assert!(render_with(plans, overlapping).is_err());
    }
    #[test]
    fn only_adjacent_publications_with_the_same_plain_selector() {
        let pairs = Routes::from([("p[i0]".into(), "im[i0]".into())]);
        for (lhs, between, rhs, ok) in [
            ("row", "", "row", true),
            ("row", "/* note */", "row", true),
            ("row", "Change();", "row", false),
            ("row", "", "other", false),
            ("Next()", "", "Next()", false),
        ] {
            let src=format!("/* 🪐 */ p[{lhs}]=DialogLastCreated();{between} im[{rhs}]=DialogControlLastCreated();");
            let at = |s: &str| src[..src.find(s).unwrap()].chars().count();
            let start = at("DialogLastCreated");
            let gets = vec![
                ("p[]".into(), "Dialog".into(), start),
                (
                    "im[]".into(),
                    "Control".into(),
                    at("DialogControlLastCreated"),
                ),
            ];
            let calls = HashMap::from([(start, start + "DialogLastCreated()".len())]);
            let found = sites(&src, pairs.clone(), gets, calls, HashSet::new()).unwrap();
            assert_eq!(found.contains_key("p[i0]"), ok);
        }
    }
}
