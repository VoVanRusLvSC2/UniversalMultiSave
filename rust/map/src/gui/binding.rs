//! Choose the root slot without moving the editor's original XML nodes.
use super::{walk, Definition, Item};
use std::collections::HashSet;
use ums_galaxy::{tokens, Kind};

fn dependency(source: &str) -> Result<bool, String> {
    let mut previous = "";
    for item in tokens(source) {
        let t = item.map_err(|e| e.to_string())?;
        if (previous == "include" && t.kind == Kind::String)
            || (previous == "bool" && t.kind == Kind::Name && t.text.starts_with("UMSW_Run"))
        {
            return Ok(true);
        }
        previous = t.text;
    }
    Ok(false)
}

/// Worker declarations and included trigger handles must precede the adapter.
/// A source can be nested in a category, in which case the slot is after the
/// whole category. The generated watcher must remain first even without waits.
pub fn position(
    items: &[Item],
    definitions: &[Definition],
    mut required: HashSet<String>,
    scripts: Vec<Item>,
    watcher: &str,
) -> Result<usize, String> {
    for (id, source) in scripts {
        if dependency(&source).map_err(|why| format!("Custom script {id}: {why}"))? {
            required.insert(id);
        }
    }
    let first = usize::from(items.first().is_some_and(|(_, id)| id == watcher));
    if required.is_empty() {
        return Ok(first);
    }
    Ok(first.max(walk(items, true, definitions, &required)?.after_scripts))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(t: &str, id: &str) -> Item {
        (t.into(), id.into())
    }
    #[test]
    fn resolves_nested_dependencies_without_matching_comments_or_literals() {
        let root = [
            item("CustomScript", "watch"),
            item("Category", "folder"),
            item("CustomScript", "later"),
        ];
        let defs = [(
            root[1].clone(),
            false,
            String::new(),
            vec![item("CustomScript", "inner")],
        )];
        let pos = |text| {
            position(
                &root,
                &defs,
                HashSet::new(),
                vec![
                    item("inner", text),
                    item(
                        "later",
                        "// bool UMSW_RunFake()\n string s=\"bool UMSW_Run\";",
                    ),
                ],
                "watch",
            )
        };
        assert_eq!(pos("/* include \"skip\" */").unwrap(), 1);
        assert_eq!(pos("include /* comment */ \"lib\"").unwrap(), 2);
        assert_eq!(pos("bool\n UMSW_Run2(int p);").unwrap(), 2);
        assert_eq!(
            position(
                &root,
                &defs,
                HashSet::from(["later".into()]),
                vec![],
                "watch"
            )
            .unwrap(),
            3
        );
        assert!(pos("/*").is_err());
    }
}
