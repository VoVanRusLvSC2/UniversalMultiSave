//! Dialog lifetimes and z-order dependencies share the same child keys.
//! Keep allocation order separate from the sorted declaration inventory.
pub mod children;
use crate::{
    inventory::dialogs::ui_escapes,
    keys::binding_key,
    templates::{fill, render, sections},
    transfer::{Names, Routes},
};
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;
static CODE: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("DialogHelpers")));

pub type Families = Vec<(String, Vec<String>)>;
#[derive(Default)]
pub struct Output {
    pub owners: Names,
    pub code: Vec<String>,
    pub notes: Vec<String>,
}

fn child_code(template: &str, owner: &str, child: &str, key: &str, suffix: &str) -> String {
    render(
        template.trim(),
        &[
            ("owner", owner),
            ("child", child),
            ("key", key),
            ("id", key),
            ("suffix", suffix),
        ],
    )
}

pub fn retirement(
    families: Families,
    children: &Names,
    imports: &Names,
    cell_keys: &Routes,
    indexed: bool,
) -> Output {
    let mut output = Output::default();
    if ui_escapes(imports) {
        return output;
    }
    let suffix = if indexed {
        r#"+"_"+IntToString(i0)"#
    } else {
        ""
    };
    for (owner, members) in families {
        if imports.contains(owner.split('.').next().unwrap())
            || imports.contains(&owner)
            || members
                .iter()
                .any(|child| !children.contains(child) || imports.contains(child))
        {
            continue;
        }
        let mut guards = vec![];
        let mut release = vec![];
        for child in &members {
            let key = cell_keys
                .get(child)
                .filter(|k| !k.is_empty())
                .cloned()
                .unwrap_or_else(|| binding_key(child, "Control"));
            guards.push(child_code(
                galaxy!("DialogChildCheck"),
                &owner,
                child,
                &key,
                suffix,
            ));
            release.push(child_code(
                galaxy!("DialogChildRelease"),
                &owner,
                child,
                &key,
                suffix,
            ));
        }
        output.code.push(render(
            galaxy!("RetireDialog"),
            &[
                ("key", &binding_key(&owner, "Dialog")),
                ("owner", &owner),
                ("suffix", suffix),
                ("parameters", if indexed { "int i0" } else { "" }),
                ("checks", &guards.join("\n    ")),
                ("release", &release.join("\n    ")),
            ],
        ));
        output.notes.push(format!(
            "DialogLifetime\tDialog\t{owner}\tPrivate constructor, {} children, explicit absence",
            members.len()
        ));
        output.owners.insert(owner);
    }
    output
}

pub fn label_resets(staged: &Routes, panels: Families) -> Output {
    let mut output = Output::default();
    let label = |child: &String| staged.get(child).is_some_and(|kind| kind == "staged_label");
    if !staged.keys().any(label) {
        return output;
    }
    output.code.push(galaxy!("StagedLabel").into());
    for (owner, members) in panels {
        // Resetting a label changes its z-order. Rebuild all later siblings
        // too, releasing in reverse order and recreating in constructor order.
        let Some(first) = members.iter().position(label) else {
            continue;
        };
        let suffix = &members[first..];
        let keys: Vec<_> = suffix
            .iter()
            .map(|child| binding_key(child, "Control"))
            .collect();
        let needed = suffix
            .iter()
            .zip(&keys)
            .filter(|(child, _)| label(child))
            .map(|(child, key)| fill(CODE["reset"], &[("key", key), ("child", child)]))
            .collect::<Vec<_>>()
            .join(" || ");
        let emit = |template: &str, reverse: bool| {
            let mut rows: Vec<_> = suffix
                .iter()
                .zip(&keys)
                .map(|(child, key)| child_code(template, &owner, child, key, ""))
                .collect();
            if reverse {
                rows.reverse()
            }
            rows.join("\n    ")
        };
        output.code.push(render(
            galaxy!("StagedSuffix"),
            &[
                ("id", &binding_key(&owner, "Dialog")),
                ("needed", &needed),
                ("guards", &emit(galaxy!("DialogChildCheck"), false)),
                ("release", &emit(galaxy!("StagedRelease"), true)),
                ("make", &emit(galaxy!("StagedMake"), false)),
            ],
        ));
        output.owners.insert(owner);
    }
    output
}

pub fn inherited(
    labels: BTreeMap<String, String>,
    scalar: &Routes,
) -> (Routes, Vec<String>, Vec<String>) {
    let mut reset = Routes::new();
    let mut checks = vec![];
    let mut notes = vec![];
    for (field, parent) in labels {
        if scalar.get(&field) != Some(&parent) || !scalar.contains_key(&parent) {
            continue;
        }
        checks.push(render(
            galaxy!("LabelCheck").trim_end(),
            &[
                ("key", &binding_key(&field, "Control")),
                ("path", &field),
                ("owner", &binding_key(&parent, "Dialog")),
            ],
        ));
        notes.push(format!("InheritedLabel\t{field}\t{parent}\tSingle owned label, automatic tint, guarded template reset"));
        reset.insert(field, parent);
    }
    (reset, checks, notes)
}

pub fn constructor(
    field: &str,
    owner: Option<&str>,
    body: &str,
    key: &str,
) -> (String, Option<String>) {
    let params = if field.contains("[i0]") { "int i0" } else { "" };
    let template = if owner.is_some() { "child" } else { "window" };
    let note=owner.map(|parent|format!("ChildRebind\tControl\t{field}\tSingle constructor on {parent}, verify parent before restore"));
    (
        fill(
            CODE[template],
            &[("key", key), ("parameters", params), ("body", body)],
        ),
        note,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resetting_a_label_rebuilds_only_its_suffix() {
        let panels = vec![(
            "box".into(),
            vec!["under".into(), "title".into(), "above".into()],
        )];
        let result = label_resets(
            &Routes::from([("title".into(), "staged_label".into())]),
            panels,
        );
        let reset = &result.code[1];
        assert!(!reset.contains("under"));
        assert!(
            reset.find("DialogControlDestroy(above)").unwrap()
                < reset.find("DialogControlDestroy(title)").unwrap()
        );
        let make = |child| {
            reset
                .find(&format!("UMSX_Child{}", binding_key(child, "Control")))
                .unwrap()
        };
        assert!(make("title") < make("above"));
    }
    #[test]
    fn only_a_closed_family_can_be_retired() {
        let families = vec![("box[i0]".into(), vec!["icon[i0]".into()])];
        let children = Names::from(["icon[i0]".into()]);
        let keys = Routes::from([("icon[i0]".into(), "cell".into())]);
        let result = retirement(families.clone(), &children, &Names::new(), &keys, true);
        assert!(result.code[0].contains(r#""cell"+"_"+IntToString(i0)"#));
        assert!(
            retirement(families.clone(), &Names::new(), &Names::new(), &keys, true)
                .code
                .is_empty()
        );
        assert!(retirement(
            families,
            &children,
            &Names::from(["DialogControlGetDialog".into()]),
            &keys,
            true
        )
        .code
        .is_empty());
    }
}
