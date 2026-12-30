//! A mixed field can hold a placement missing from Regions. Only a published
//! rectangle that is still the field's current handle can supply recipe 2.
//! The 256 recent constructors can have expired or belong to an earlier load.
use crate::{
    keys::binding_key,
    packed::{delimiters, positions, tokens, Words},
};
use std::collections::BTreeSet;

const PREFIX: &str = "UMSF50_VisionRect";
const RECIPE: &str = "int UMSR47_Recipe(region area) {";
const END: &str = "    return 0;\n}\nregion UMSR47_Placed(int recipe) {";

fn name(path: &str) -> String {
    format!("{PREFIX}{}", binding_key(path, "region"))
}

fn lookup(path: &str) -> String {
    format!(
        "    if (area!=null && area=={}()) {{ return 2; }}\n",
        name(path)
    )
}

pub fn definition(path: &str) -> String {
    let key = binding_key(path, "region");
    format!(
        "region {PREFIX}{key}() {{\n    if ({path}==umsf50Rectangle{key}) {{ return {path}; }}\n    return null;\n}}\n"
    )
}

/// This runs after the observer pass, only in a component with constructor
/// witnesses. Placed IDs, live slots and fully known recipes keep priority.
pub fn bind(script: &mut String, path: &str) -> bool {
    if script.matches(RECIPE).count() != 1
        || script.matches(END).count() != 1
        || script.contains(&name(path))
    {
        return false;
    }
    let start = script.find(RECIPE).unwrap();
    let end = script.find(END).unwrap();
    if start >= end {
        return false;
    }
    script.insert_str(end, &lookup(path));
    script.insert_str(start, &format!("region {}();\n", name(path)));
    true
}

pub(super) fn verify(words: Words, paths: &BTreeSet<&str>) -> Result<(), String> {
    let calls = words.iter().filter(|w| w.starts_with(PREFIX)).count();
    if calls != paths.len() * 3 {
        return Err("Missing or unexpected rectangle vision binding".into());
    }
    if paths.is_empty() {
        return Ok(());
    }
    let mut tail = String::new();
    for &path in paths {
        let declaration = format!("region {}();", name(path));
        let cell = format!("umsf50Rectangle{}", binding_key(path, "region"));
        // The declaration, publisher, save guard and lookup are the only
        // legal references to this witness. Reject untracked assignments.
        if positions(words, &tokens(&declaration)?).count() != 1
            || positions(words, &tokens(&definition(path))?).count() != 1
            || words.iter().filter(|w| **w == cell).count() != 4
        {
            return Err(format!("Invalid rectangle vision source {path}"));
        }
        tail.push_str(&lookup(path));
    }
    let head = tokens(RECIPE)?;
    let mut starts = positions(words, &head);
    let Some(open) = starts.next().map(|pos| pos + head.len() - 1) else {
        return Err("Missing vision recipe".into());
    };
    let end = delimiters(words)?[open];
    tail.push_str("return 0; }");
    if starts.next().is_some() || !words[open..=end].ends_with(&tokens(&tail)?) {
        return Err("Invalid rectangle vision fallback".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vision::{Context, Mixed, Registry};

    fn header() -> String {
        let mut registry = Registry::default();
        registry.ids = vec![6];
        let mixed = Mixed::from([(
            "known".into(),
            (vec![6], vec!["VisRevealerCreate/2/1".into()]),
        )]);
        registry
            .generate(&Context::default(), &Default::default(), &[], &mixed)
            .unwrap()
            .unwrap()
            .header
    }

    #[test]
    fn checked_handles_follow_known_recipes_and_reject_foreign_handles() {
        let mut script = header();
        let paths = BTreeSet::from(["alias", "grid"]);
        for &path in &paths {
            let key = binding_key(path, "region");
            assert!(bind(&mut script, path));
            assert!(!bind(&mut script, path));
            script.push_str(&super::super::mixed(path, &key, "6", true).unwrap());
            script.push_str(&definition(path));
        }
        let check = |s: &str| verify(&tokens(s).unwrap(), &paths);
        assert_eq!(check(&script), Ok(()));
        assert!(
            script.find("area==RegionFromId(6)").unwrap() < script.find(&lookup("alias")).unwrap()
        );
        assert!(
            script.find("UMSR49_MixedRecipe(area)").unwrap()
                < script.find(&lookup("alias")).unwrap()
        );
        assert!(verify(&tokens(&script).unwrap(), &BTreeSet::new()).is_err());
        let cell = format!("umsf50Rectangle{}", binding_key("grid", "region"));
        for bad in [
            script.replace("grid==umsf50Rectangle", "grid!=umsf50Rectangle"),
            script.replace(&lookup("grid"), &lookup("alias")),
            script.replace(&lookup("grid"), ""),
            script.replace(
                "area!=null && area==UMSF50_VisionRect",
                "area!=null || area==UMSF50_VisionRect",
            ),
            format!("{script}void forge(){{ {cell}=grid; }}"),
        ] {
            assert!(check(&bad).is_err());
        }
    }

    #[test]
    fn missing_or_ambiguous_owner_is_unchanged() {
        for mut script in [String::new(), header().repeat(2), header().replace(END, "")] {
            let before = script.clone();
            assert!(!bind(&mut script, "grid"));
            assert_eq!(script, before);
        }
    }
}
