//! A scalar dialog owns individual controls followed by one complete row
//! loop. All children must already have an independent, live stock codec.
use super::{at, declaration, single, BTreeMap, Layout, Member, Names, Syntax, Value};
use ums_galaxy::transfer::seat_windows::rows::Rows;

pub(in super::super) fn direct(
    syntax: &Syntax<'_>,
    tree: &Value,
    parent: &str,
    expected: &BTreeMap<String, (String, usize)>,
    imports: &Names,
) -> Option<Layout> {
    let w = &tree["widgets"];
    if imports.contains(parent)
        || ["destroyed", "invalidWrites"].iter().any(|k| {
            w[*k]
                .as_array()
                .is_some_and(|a| a.iter().any(|r| r == parent))
        })
        || ["unprovenGetters", "widgetRetirements"].iter().any(|k| {
            w[*k]
                .as_array()
                .is_some_and(|a| a.iter().any(|r| r[0] == parent))
        })
    {
        return None;
    }
    let summary = single(w, "windowEffects", parent)?;
    if summary[1] != 1
        || !summary[4].as_array()?.is_empty()
        || !summary[2].as_array()?.iter().all(|op| {
            matches!(
                op.as_str(),
                Some(
                    "DialogSetVisible"
                        | "DialogSetImageVisible"
                        | "DialogIsVisible"
                        | "EventDialogOwnerRead"
                )
            )
        })
    {
        return None;
    }
    let mut effects = summary[3]
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect::<Option<Vec<_>>>()?;
    let mut constructors = expected
        .values()
        .map(|(kind, n)| {
            if *n < 2 {
                return None;
            }
            Some(format!(
                "libNtve_gf_CreateDialogItem{}",
                kind.strip_prefix("c_triggerControlType")?
            ))
        })
        .collect::<Option<Vec<_>>>()?;
    effects.sort_unstable();
    constructors.sort_unstable();
    if effects != constructors {
        return None;
    }
    let mut actual = Vec::new();
    for (i, word) in syntax.items.iter().enumerate() {
        if word.text == parent
            && i >= 2
            && syntax.items[i - 1].text == "("
            && syntax.items[i - 2]
                .text
                .starts_with("libNtve_gf_CreateDialogItem")
        {
            actual.push(syntax.items[i - 2].text);
        }
    }
    actual.sort_unstable();
    if actual != constructors {
        return None;
    }
    layout(syntax, tree, parent, expected, imports)
}

pub(super) fn recover(
    syntax: &Syntax<'_>,
    tree: &Value,
    parent: &str,
    expected: &BTreeMap<String, (String, usize)>,
    imports: &Names,
) -> Option<Layout> {
    let w = &tree["widgets"];
    let summary = single(w, "windowEffects", parent)?;
    if parent.contains('[')
        || !summary[2]
            .as_array()?
            .iter()
            .all(|op| op == "DialogSetVisible" || op == "DialogIsVisible")
        || !summary[3].as_array()?.is_empty()
        || !summary[4].as_array()?.is_empty()
    {
        return None;
    }
    layout(syntax, tree, parent, expected, imports)
}

fn layout(
    syntax: &Syntax<'_>,
    tree: &Value,
    parent: &str,
    expected: &BTreeMap<String, (String, usize)>,
    imports: &Names,
) -> Option<Layout> {
    let t = &syntax.items;
    let w = &tree["widgets"];
    let source = single(w, "widgetOwners", parent)?;
    let origin = source[2].as_str()?;
    let publication = single(w, "assignmentAxes", parent)?;
    if source[1] != "Dialog" || !origin.starts_with('#') || !publication[1].is_null() {
        return None;
    }
    let getter = at(t, &publication[2])?;
    let mut order = BTreeMap::new();
    let mut counter = None;
    for (path, (ty, n)) in expected {
        let field = declaration(path);
        let owner = single(w, "widgetOwners", &field)?;
        let slot = single(w, "assignmentAxes", &field)?;
        if owner[1] != "Control"
            || owner[2] != origin && owner[2] != parent
            || imports.contains(path.split(['.', '[']).next()?)
            || ["invalidWrites", "destroyed"].iter().any(|k| {
                w[*k]
                    .as_array()
                    .is_some_and(|v| v.iter().any(|r| r == &field))
            })
            || ["unprovenGetters", "widgetRetirements"].iter().any(|k| {
                w[*k]
                    .as_array()
                    .is_some_and(|v| v.iter().any(|r| r[0] == field))
            })
        {
            return None;
        }
        let repeated = *n > 1;
        if repeated {
            let [index] = slot[1].as_array()?.as_slice() else {
                return None;
            };
            let pair = (index.as_str()?.to_owned(), *n);
            if !path.ends_with("[i0]") || counter.as_ref().is_some_and(|c| c != &pair) {
                return None;
            }
            counter = Some(pair);
        } else if path.contains('[') || !slot[1].is_null() {
            return None;
        }
        let kind = match ty.as_str() {
            "c_triggerControlTypeImage" => "Image",
            "c_triggerControlTypeLabel" => "Label",
            "c_triggerControlTypeButton" => "Button",
            _ => return None,
        };
        let pos = at(t, &slot[2])?;
        if pos <= getter
            || order
                .insert(
                    pos,
                    Member {
                        kind,
                        path: Some(path.clone()),
                        repeated,
                        alternate: false,
                    },
                )
                .is_some()
        {
            return None;
        }
    }
    let (axis, width) = counter?;
    let children = order.into_values().collect::<Vec<_>>();
    let rows = Rows {
        parent: parent.into(),
        axis: axis.clone(),
        width,
        children: children
            .iter()
            .map(|m| (m.path.clone().unwrap(), m.kind.to_owned()))
            .collect(),
    };
    let words = t.iter().map(|t| t.text).collect::<Vec<_>>();
    let mark = rows.publication(&words, false)?;
    // The creation, publication and last child must belong to this body.
    if mark + parent.split('.').count() * 2 + 1 != getter {
        return None;
    }
    let end = words.get(getter..)?.iter().position(|&s| s == "}")? + getter;
    let create = words[..mark].iter().rposition(|&s| s == "DialogCreate")?;
    for pair in words.get(create..end)?.windows(2) {
        let op = pair[0];
        if pair[1] == "("
            && (op.starts_with('_') || op.chars().next()?.is_alphabetic())
            && op != "for"
            && !super::boundary::stock(tree, imports, op)
        {
            return None;
        }
    }
    Some(Layout {
        owner: parent.to_owned(),
        width: 1,
        axis: None,
        repeat: Some((axis, width - 1)),
        children,
        markers: vec![],
        helper: None,
        seats: None,
        rows: Some(rows),
        in_script: true,
    })
}
