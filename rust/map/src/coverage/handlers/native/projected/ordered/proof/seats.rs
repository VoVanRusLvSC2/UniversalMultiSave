//! Same-index publications cannot yield between the parent and its children.
//! Membership comes from the saved Live bits, never the current active group.
use super::{at, declaration, kind, single, BTreeMap, Layout, Member, Names, Syntax, Value};
use ums_galaxy::transfer::seat_windows::Family;

pub(super) fn recover(
    syntax: &Syntax<'_>,
    tree: &Value,
    path: &str,
    width: usize,
    expected: &BTreeMap<String, (String, usize)>,
    imports: &Names,
) -> Option<Layout> {
    let w = &tree["widgets"];
    let family = declaration(path);
    let publication = single(w, "assignmentAxes", &family)?;
    let [axis] = publication[1].as_array()?.as_slice() else {
        return None;
    };
    let axis = axis.as_str()?;
    let t = &syntax.items;
    let getter = at(t, &publication[2])?;
    let next = t[..getter]
        .iter()
        .rposition(|v| v.text == "PlayerGroupNextPlayer")?;
    let group = t.get(next + 2)?.text;
    let mut members = BTreeMap::new();
    for (p, (ty, n)) in expected {
        let child = declaration(p);
        let owner = single(w, "widgetOwners", &child)?;
        let slot = single(w, "assignmentAxes", &child)?;
        if *n != width
            || slot[1] != publication[1]
            || owner[1] != "Control"
            || owner[2] != family
            || imports.contains(p.split('[').next()?)
            || imports.contains(&child)
        {
            return None;
        }
        let cursor = at(t, &slot[2])?;
        let site = t[..cursor].iter().rposition(|v| kind(v.text).is_some())?;
        let method = t[site].text;
        let native = kind(method)?;
        if imports.contains(method)
            || *ty != format!("c_triggerControlType{native}")
            || members
                .insert(
                    cursor,
                    Member {
                        kind: native,
                        path: Some(p.clone()),
                        repeated: false,
                        alternate: false,
                    },
                )
                .is_some()
        {
            return None;
        }
    }
    let children = members.into_values().collect::<Vec<_>>();
    let seats = Family {
        parent: path.to_owned(),
        axis: axis.into(),
        group: group.into(),
        width,
        children: children
            .iter()
            .map(|m| (m.path.clone().unwrap(), m.kind.to_owned()))
            .collect(),
    };
    let tokens = t.iter().map(|v| v.text).collect::<Vec<_>>();
    let mark = seats.publication(&tokens, false, false)?;
    // The recipe must be the same site Recovery resolved, including through
    // LastCreated. Reject script functions shadowing any constructor or getter.
    if mark + 6 != getter
        || tree["functions"].as_array()?.iter().any(|row| {
            row[2].as_str().is_some_and(|name| {
                kind(name).is_some()
                    || matches!(
                        name,
                        "StringExternal"
                            | "DialogCreate"
                            | "DialogSetTitle"
                            | "DialogLastCreated"
                            | "DialogControlLastCreated"
                            | "PlayerGroupNextPlayer"
                            | "PlayerGroupActive"
                            | "ColorWithAlpha"
                            | "Color"
                            | "StringToText"
                    )
            })
        })
    {
        return None;
    }
    Some(Layout {
        owner: path.to_owned(),
        axis: Some(axis.into()),
        repeat: None,
        width,
        children,
        markers: vec![],
        helper: None,
        seats: Some(seats),
        rows: None,
        in_script: false,
    })
}
