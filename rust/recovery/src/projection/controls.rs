//! A control stored across a wait needs unambiguous ownership across
//! every file. One broken syntax tree invalidates the combined proof.
use super::{name, rows, Analysis, Failure, Value};
use ums_galaxy::frames::control_slots::Registry;
use ums_galaxy::inventory::widget_sites::Borrow;

fn include(registry: &mut Registry, tree: &Value) -> Result<bool, Failure> {
    if !rows(tree, "errors")?.is_empty() {
        return Ok(false);
    }
    for f in rows(tree, "functions")? {
        let symbol = name(&f[2])?;
        if symbol.contains("Dialog") {
            registry.shadowed.insert(symbol);
        }
    }
    let Some(widgets) = tree.get("widgets") else {
        return Ok(true);
    };
    if !widgets.is_object() {
        return Err(Failure::Query("Invalid Recovery widget index".into()));
    }
    if widgets.get("invalidWrites").is_some() {
        registry.reject(
            rows(widgets, "invalidWrites")?
                .iter()
                .map(name)
                .collect::<Result<_, _>>()?,
        );
    }
    for key in ["registrations", "directWidgets"] {
        if widgets.get(key).is_some() {
            for row in rows(widgets, key)? {
                registry.record(name(&row[0])?, &name(&row[1])?);
            }
        }
    }
    Ok(true)
}

// Exported GUI wrappers use the same private mailboxes as include-owned
// controls. Classify their arguments while we still have the original AST.
// The field planner must separately prove that each source is tracked.
fn exported(tree: &Value, others: &[String]) -> Result<Vec<Borrow>, Failure> {
    let w = &tree["widgets"];
    let Some(entries) = w["borrowedControls"].as_array().filter(|v| !v.is_empty()) else {
        return Ok(vec![]);
    };
    // Index publications once. Every write including a second site for
    // the same array must be a tracked control getter with the right rank.
    use std::collections::HashSet;
    let slots = rows(w, "claimSlots")?
        .iter()
        .filter_map(|s| {
            let field = s[0].as_str()?;
            let axes = s[1].as_array()?;
            (!axes.is_empty() && axes.len() == field.matches("[]").count())
                .then_some((field, s[2].as_u64()?))
        })
        .collect::<HashSet<_>>();
    let mut blocked = HashSet::new();
    for key in ["invalidWrites", "destroyed"] {
        blocked.extend(rows(w, key)?.iter().filter_map(Value::as_str));
    }
    for key in ["widgetRetirements", "unprovenGetters", "directWidgets"] {
        blocked.extend(rows(w, key)?.iter().filter_map(|r| r[0].as_str()));
    }
    // A worker-local window has its own invocation token. Its controls
    // cannot use the global field key if another invocation replaces it.
    let globals = rows(w, "registrations")?
        .iter()
        .filter_map(|r| r[0].as_str())
        .collect::<HashSet<_>>();
    let owners = rows(w, "widgetOwners")?;
    let dialogs = owners
        .iter()
        .filter(|r| r[1] == "Dialog" && r[0].as_str().is_some_and(|p| globals.contains(p)))
        .filter_map(|r| r[2].as_str())
        .collect::<HashSet<_>>();
    let mut anchored = HashSet::new();
    for row in owners {
        let Some(field) = row[0].as_str() else {
            continue;
        };
        if row[1] == "Control"
            && row[2].as_str().is_some_and(|owner| {
                globals.contains(owner) || owner.starts_with('#') && dialogs.contains(owner)
            })
        {
            anchored.insert(field);
        } else {
            blocked.insert(field);
        }
    }
    let mut published = HashSet::new();
    for entry in rows(w, "registrations")? {
        let Some(field) = entry[0].as_str() else {
            continue;
        };
        if entry[1] == "Control"
            && entry[2]
                .as_u64()
                .is_some_and(|site| slots.contains(&(field, site)))
        {
            published.insert(field);
        } else {
            blocked.insert(field);
        }
    }
    let external = |name: &str| others.iter().any(|s| s.contains(name));
    let mut result = vec![];
    for row in entries {
        let binding: Borrow =
            serde_json::from_value(row.clone()).map_err(|e| Failure::Query(e.to_string()))?;
        let ((callback, _), fields, private) = &binding;
        if matches!(private.as_slice(), [_,_,name] if name==callback)
            && !private.iter().any(|n| external(n))
            && !fields.is_empty()
            && fields.iter().all(|field| {
                anchored.contains(field.as_str())
                    && published.contains(field.as_str())
                    && !blocked.contains(field.as_str())
                    && !external(field.split(['.', '[']).next().unwrap_or(field))
            })
        {
            result.push(binding);
        }
    }
    Ok(result)
}

impl Analysis<'_> {
    pub fn frame_controls(&mut self, sources: &[String]) -> Result<Registry, Failure> {
        self.collect_controls(sources, false).map(|p| p.0)
    }

    pub fn control_transfers(
        &mut self,
        sources: &[String],
    ) -> Result<(Registry, Vec<Borrow>), Failure> {
        self.collect_controls(sources, true)
    }

    fn collect_controls(
        &mut self,
        sources: &[String],
        project: bool,
    ) -> Result<(Registry, Vec<Borrow>), Failure> {
        let mut registry = Registry::default();
        let mut borrowed = vec![];
        if sources.iter().any(|s| s.contains("DialogControl")) {
            for (i, source) in sources.iter().enumerate() {
                let raw = self.worker.tree(self.cache, self.policy, source.clone())?;
                let tree = crate::parse::decode(&raw)?;
                if !include(&mut registry, &tree)? {
                    return Ok(Default::default());
                }
                if project && i == 0 {
                    borrowed = exported(&tree, &sources[1..])?;
                }
            }
        }
        Ok((registry, borrowed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn aliases_and_untracked_writes_in_another_file_reject_a_slot() {
        let mut r = Registry::default();
        let data = json!({"errors":[],"functions":[],"widgets":{"directWidgets":[["a","Control"],["b","Control"],["c","Control"]]}});
        assert!(include(&mut r, &data).unwrap());
        let other = json!({"errors":[],"functions":[[0,0,"DialogControlCreate"]],"widgets":{"registrations":[["a","Dialog"]],"invalidWrites":["b"]}});
        assert!(include(&mut r, &other).unwrap());
        assert_eq!(r.controls().collect::<Vec<_>>(), ["c"]);
        assert!(r.shadowed.contains("DialogControlCreate"));
        assert!(!include(&mut r, &json!({"errors":["parse"]})).unwrap());
        assert!(include(
            &mut r,
            &json!({"errors":[],"functions":[],"widgets":{"directWidgets":[[]]}})
        )
        .is_err());
    }
}
