//! A control stored across a wait needs unambiguous ownership across
//! every file. One broken syntax tree invalidates the combined proof.
use super::{name, rows, Analysis, Failure, Value};
use ums_galaxy::frames::control_slots::Registry;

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

impl Analysis<'_> {
    pub fn frame_controls(&mut self, sources: &[String]) -> Result<Registry, Failure> {
        let mut registry = Registry::default();
        if sources.iter().any(|s| s.contains("DialogControl")) {
            for source in sources {
                let raw = self.worker.tree(self.cache, self.policy, source.clone())?;
                if !include(&mut registry, &crate::parse::decode(&raw)?)? {
                    return Ok(Registry::default());
                }
            }
        }
        Ok(registry)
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
