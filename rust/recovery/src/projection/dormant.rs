//! An unused callback in the published map may be reached through an
//! include. Keep the map proof separate from the final linked-tree check.
use super::{Analysis, Failure};
use serde_json::Value;
use ums_galaxy::{
    inventory::widget_sites::lifetime::{Candidates, Handles},
    transfer::Names,
};

fn decode(tree: &Value) -> Result<Candidates, Failure> {
    let bad = |e: serde_json::Error| Failure::Query(format!("Invalid dormant UI facts: {e}"));
    let globals = tree["state"]["globals"]
        .as_array()
        .ok_or_else(|| Failure::Query("Expected global declarations".into()))?;
    let mut triggers = Names::new();
    for row in globals {
        if row[1] == "trigger" {
            triggers.insert(serde_json::from_value(row[0].clone()).map_err(bad)?);
        }
    }
    let facts = &tree["widgets"];
    Ok(Candidates {
        dormant: serde_json::from_value(facts["dormant"].clone()).map_err(bad)?,
        unused: serde_json::from_value(facts["unusedActions"].clone()).map_err(bad)?,
        globals: triggers,
        readers: serde_json::from_value(facts["sentinelReads"].clone()).map_err(bad)?,
        vacant: serde_json::from_value(facts["vacant"].clone()).map_err(bad)?,
    })
}

fn valid(tree: &Value) -> Result<bool, Failure> {
    Ok(super::rows(tree, "errors")?.is_empty()
        && !super::rows(tree, "functions")?.iter().any(|row| {
            row[2]
                .as_str()
                .is_some_and(|s| super::dialogs::DESTROY.contains(&s))
        }))
}

impl Analysis<'_> {
    pub fn dormant_widgets(
        &mut self,
        exported: &str,
        includes: &Names,
        others: &[String],
    ) -> Result<Handles, Failure> {
        if !exported.contains("c_invalidDialog") {
            return Ok(Handles::default());
        }
        // A shadow declaration can redirect native calls in another file.
        // Query the same cached syntax trees as the private dialog planner.
        for source in others
            .iter()
            .filter(|s| super::dialogs::DESTROY.iter().any(|name| s.contains(name)))
        {
            let raw = self.worker.tree(self.cache, self.policy, source.clone())?;
            if !valid(&crate::parse::decode(&raw)?)? {
                return Ok(Handles::default());
            }
        }
        let raw = self
            .worker
            .tree(self.cache, self.policy, exported.to_owned())?;
        let tree = crate::parse::decode(&raw)?;
        if !valid(&tree)? {
            return Ok(Handles::default());
        }
        Ok(decode(&tree)?.classify(includes, others))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn external_uses_cancel_only_eligible_proofs() {
        let tree = serde_json::json!({"state":{"globals":[["t","trigger"],["n","int"]]},
            "widgets":{"dormant":[],"unusedActions":["hidden","exported"],
            "sentinelReads":[["gv_slot",["read_slot"]]],"vacant":[]}});
        let facts = decode(&tree)
            .unwrap()
            .classify(&Names::new(), &["exported(); read_slot();".into()]);
        assert_eq!(facts.unused, Names::from(["hidden".into()]));
        assert!(facts.readers.is_empty());
        assert!(decode(&tree)
            .unwrap()
            .classify(&Names::from(["t".into()]), &[])
            .unused
            .is_empty());
        assert!(decode(&serde_json::json!({})).is_err());
    }
}
