//! Bind map and dependency handles only when the entire set of assignments
//! can be reconstructed from real map objects or a unique scalar trigger.
use super::{input, invalid, literal, Analysis};
use crate::{parse::decode, Failure, Scalar};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Names = BTreeSet<String>;
pub type ByName = BTreeMap<String, String>;
/// Target, publisher, arguments, image, and constructor counts by publication
/// order (same call, strict predecessor, independent or unknown), and direct
/// publishers covering every independent creation if such a cut exists.
pub type ProviderWindow = (
    String,
    String,
    [String; 6],
    String,
    [usize; 3],
    Vec<String>,
    Vec<ProviderCaption>,
);
/// Field, anonymous panel arguments, label arguments, style, text setters and optional border.
pub type ProviderCaption = (String, [String; 6], [String; 9], String, usize, String);

#[derive(Default, Debug)]
pub struct Targets {
    pub areas: BTreeMap<String, BTreeSet<i32>>,
    pub triggers: BTreeMap<String, Names>,
}

fn unique_triggers(tree: &Value) -> Result<Names, Failure> {
    let mut globals = Names::new();
    let mut triggers = Names::new();
    for row in tree["state"]["globals"]
        .as_array()
        .ok_or_else(|| invalid("Invalid globals in dependency"))?
    {
        let name = row[0]
            .as_str()
            .ok_or_else(|| invalid("Missing global identifier"))?;
        if !globals.insert(name.to_owned()) {
            triggers.remove(name);
        } else if row[1] == "trigger" && row[2].as_array().is_some_and(Vec::is_empty) {
            triggers.insert(name.to_owned());
        }
    }
    Ok(triggers)
}

fn verified(names: &ByName, table: &Value, placed: &[i32], triggers: &Names) -> Targets {
    let mut result = Targets::default();
    let areas: BTreeSet<_> = placed.iter().copied().collect();
    for (name, kind) in names {
        let Some(items) = table[name].as_array().filter(|v| !v.is_empty()) else {
            continue;
        };
        match kind.as_str() {
            "region" => {
                let ids = items
                    .iter()
                    .map(|id| {
                        i32::try_from(id.as_i64()?)
                            .ok()
                            .filter(|i| areas.contains(i))
                    })
                    .collect::<Option<_>>();
                if let Some(ids) = ids {
                    result.areas.insert(name.clone(), ids);
                }
            }
            "trigger" => {
                let ids = items
                    .iter()
                    .map(|id| triggers.get(id.as_str()?).cloned())
                    .collect::<Option<_>>();
                if let Some(ids) = ids {
                    result.triggers.insert(name.clone(), ids);
                }
            }
            _ => {}
        }
    }
    result
}

pub type LibraryFunction = (
    String,
    String,
    Vec<ums_galaxy::effects::Site>,
    Vec<ums_galaxy::effects::Site>,
);
impl Analysis<'_> {
    /// Headers without bodies must also parse before trusting the call graph.
    pub fn library_functions(
        &self,
        effects: &ums_galaxy::effects::Effects,
        files: &[(String, String)],
    ) -> Result<Vec<LibraryFunction>, Failure> {
        let mut vm = self.project_session()?;
        let mut functions = Vec::new();
        for (path, body) in files {
            let raw = vm.tree(self.cache, self.policy, body.clone())?;
            let syntax = crate::projection::project(&decode(&raw)?)?
                .ok_or_else(|| Failure::InvalidPlan(format!("Incomplete library AST in {path}")))?;
            if body.contains('{') {
                for f in effects
                    .functions(body, Some(syntax))
                    .map_err(Failure::InvalidPlan)?
                {
                    functions.push((path.clone(), f.name, f.calls, f.waits));
                }
            }
        }
        Ok(functions)
    }

    pub fn global_triggers(&self, source: &str) -> Result<Names, Failure> {
        let raw = self
            .project_session()?
            .tree(self.cache, self.policy, source.to_owned())?;
        let tree = decode(&raw)?;
        if tree["errors"].as_array().is_some_and(Vec::is_empty) {
            unique_triggers(&tree)
        } else {
            Ok(Names::new())
        }
    }

    /// XML identifies potential immutable frames. Require the complete
    /// reachable source to prove that no script observes or aliases them.
    pub fn isolated_layouts(
        &mut self,
        sources: &[String],
        candidates: Vec<(String, (String, String))>,
    ) -> Result<BTreeMap<String, (String, String)>, Failure> {
        if candidates.is_empty() {
            return Ok(BTreeMap::new());
        }
        let mut unique = BTreeMap::new();
        let mut conflicts = Names::new();
        for (name, rule) in candidates {
            if unique.insert(name.clone(), rule).is_some() {
                conflicts.insert(name);
            }
        }
        unique.retain(|name, _| !conflicts.contains(name));
        let requested = unique.iter().collect::<Vec<_>>();
        let result = self.result(
            "umsPassiveLayouts",
            &[
                Scalar::Text(input(sources.join("\n"))),
                Scalar::Text(literal(&json!(requested))),
            ],
        )?;
        let verified: Names = serde_json::from_value(result)
            .map_err(|_| invalid("Invalid layout isolation evidence"))?;
        if verified.iter().any(|name| !unique.contains_key(name)) {
            return Err(invalid("Unexpected layout isolation target"));
        }
        unique.retain(|name, _| verified.contains(name));
        Ok(unique)
    }

    /// A constant is a scoped provider recipe, never an arbitrary Galaxy expression.
    pub fn initial_layouts(
        &mut self,
        sources: &[String],
        hooks: &BTreeMap<String, (String, String)>,
    ) -> Result<BTreeMap<String, Option<String>>, Failure> {
        if sources.len() < 2 || hooks.is_empty() {
            return Ok(BTreeMap::new());
        }
        let rows = hooks.iter().collect::<Vec<_>>();
        let result = self.result(
            "umsPassiveLayouts",
            &[
                Scalar::Text(input(sources.join("\n"))),
                Scalar::Text(literal(&json!(rows))),
                Scalar::Null,
                Scalar::Boolean(true),
            ],
        )?;
        let fields: Vec<(String, Option<String>)> = serde_json::from_value(result)
            .map_err(|_| invalid("Invalid XML initialization proof"))?;
        let mut output = BTreeMap::new();
        for (field, caption) in fields {
            let Some((kind, _)) = hooks.get(&field) else {
                return Err(invalid("Unknown XML initialization target"));
            };
            match (kind.as_str(), caption.as_deref()) {
                ("c_triggerControlTypePanel", None) => {}
                ("c_triggerControlTypeLabel", Some(literal)) => {
                    let Some(key) = literal.strip_prefix('"').and_then(|v| v.strip_suffix('"'))
                    else {
                        continue;
                    };
                    if key.is_empty()
                        || !key
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"/_-.".contains(&b))
                    {
                        continue;
                    }
                }
                _ => return Err(invalid("Mismatched XML initialization recipe")),
            }
            if output.insert(field, caption).is_some() {
                return Err(invalid("Ambiguous XML initialization target"));
            }
        }
        Ok(output)
    }

    pub fn fading_layouts(
        &mut self,
        sources: &[String],
        hooks: &BTreeMap<String, (String, String)>,
    ) -> Result<BTreeMap<String, usize>, Failure> {
        if sources.len() < 2 || hooks.is_empty() {
            return Ok(BTreeMap::new());
        }
        let rows = hooks.iter().collect::<Vec<_>>();
        let result = self.result(
            "umsPassiveLayouts",
            &[
                Scalar::Text(input(sources.join("\n"))),
                Scalar::Text(literal(&json!(rows))),
                Scalar::Text(input(sources[0].clone())),
            ],
        )?;
        let fields: Vec<(String, usize)> =
            serde_json::from_value(result).map_err(|_| invalid("Invalid XML transition proof"))?;
        let mut output = BTreeMap::new();
        for (field, count) in fields {
            if count == 0 || !hooks.contains_key(&field) || output.insert(field, count).is_some() {
                return Err(invalid("Unexpected XML transition target"));
            }
        }
        Ok(output)
    }

    pub fn provider_windows(
        &mut self,
        source: &str,
        map: &str,
        fields: &[String],
    ) -> Result<Vec<ProviderWindow>, Failure> {
        let result = self.result(
            "umsProviderWindows",
            &[
                Scalar::Text(input(source.to_owned())),
                Scalar::Text(literal(&json!(fields))),
                Scalar::Text(input(map.to_owned())),
            ],
        )?;
        serde_json::from_value(result).map_err(|_| invalid("Invalid provider window recipe"))
    }

    pub fn reference_targets(
        &mut self,
        source: &str,
        names: &ByName,
        placed: &[i32],
    ) -> Result<Targets, Failure> {
        if names.is_empty() {
            return Ok(Targets::default());
        }
        let keys = names.keys().collect::<Vec<_>>();
        let table = self.result(
            "umsStaticReferences",
            &[
                Scalar::Text(input(source.to_owned())),
                Scalar::Text(literal(&json!(keys))),
            ],
        )?;
        if table.is_null() {
            return Ok(Targets::default());
        }
        let mut triggers = Names::new();
        if names.values().any(|kind| kind == "trigger") {
            triggers = self.global_triggers(source)?;
        }
        Ok(verified(names, &table, placed, &triggers))
    }

    /// Re-evaluate the whole linked program. A new writer or a changed
    /// ordinal order invalidates the alias even if each ID exists separately.
    pub fn read_only_areas(
        &mut self,
        sources: Vec<String>,
        candidates: BTreeMap<String, Vec<i32>>,
        placed: &[i32],
    ) -> Result<Names, Failure> {
        if candidates.is_empty() || sources.is_empty() {
            return Ok(Names::new());
        }
        let names = candidates
            .keys()
            .map(|n| (n.clone(), "region".to_owned()))
            .collect::<ByName>();
        let table = self.result(
            "umsReadOnlyAreas",
            &[
                Scalar::Text(input(sources.join("\n"))),
                Scalar::Text(literal(&json!(names.keys().collect::<Vec<_>>()))),
            ],
        )?;
        let proof = verified(&names, &table, placed, &Names::new());
        Ok(proof
            .areas
            .into_iter()
            .filter_map(|(name, ids)| ids.iter().eq(candidates[&name].iter()).then_some(name))
            .collect())
    }

    pub fn imported_handlers(&mut self, source: &str, names: Names) -> Result<ByName, Failure> {
        if names.is_empty() {
            return Ok(ByName::new());
        }
        let handlers = self.result(
            "umsImportedTriggers",
            &[
                Scalar::Text(input(source.to_owned())),
                Scalar::Text(literal(&json!(names))),
            ],
        )?;
        serde_json::from_value(handlers).map_err(|_| invalid("Invalid imported callback bindings"))
    }

    pub fn timed_helpers(&mut self, body: &str, lib: &str) -> Result<Names, Failure> {
        if !body.contains("libNtve_gf_KillModel") {
            return Ok(Names::new());
        }
        let raw = self.result(
            "umsLifetimeHelpers",
            &[Scalar::Text(input(body.to_owned()))],
        )?;
        if raw.is_null() {
            return Ok(Names::new());
        }
        let mut helpers: Names =
            serde_json::from_value(raw).map_err(|_| invalid("Invalid lifetime helper set"))?;
        let prefix = format!(
            "lib{}_",
            lib.get(3..).ok_or_else(|| invalid("Invalid library ID"))?
        );
        helpers.retain(|name| name.starts_with(&prefix));
        Ok(helpers)
    }

    pub fn static_config(&mut self, script: &str, code: &str, name: &str) -> Result<bool, Failure> {
        let mut count = |source: &str| {
            self.result(
                "umsConfigWrites",
                &[
                    Scalar::Text(input(source.to_owned())),
                    Scalar::Text(name.to_owned()),
                ],
            )
        };
        Ok(count(script)? == json!([1, 0]) && count(code)? == json!([0, 1]))
    }

    pub fn player_vision(
        &mut self,
        source: &str,
        name: &str,
        placed: &[i32],
    ) -> Result<Option<i32>, Failure> {
        self.vision_origin(source, name, placed, false)
    }

    /// Check the provider alone as well as the linked program. Enable calls
    /// outside the editable script cannot update the runtime's active flag.
    pub fn vision_origin(
        &mut self,
        source: &str,
        name: &str,
        placed: &[i32],
        provider_only: bool,
    ) -> Result<Option<i32>, Failure> {
        let value = self.worker.analyze(
            self.cache,
            self.policy,
            "umsPlayerVision",
            &[
                Scalar::Text(input(source.to_owned())),
                Scalar::Text(name.to_owned()),
                Scalar::Boolean(provider_only),
            ],
        )?;
        Ok(match value {
            Scalar::Integer(id) if id > 0 && placed.contains(&id) => Some(id),
            Scalar::Number(f)
                if f > 0.0 && f == f64::from(f as i32) && placed.contains(&(f as i32)) =>
            {
                Some(f as i32)
            }
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_unresolved_branch_invalidates_the_whole_alias() {
        let tree = json!({"state":{"globals":[["gt_X","trigger",[],1],["gt_X","trigger",[],2],
            ["gt_List","trigger",["4"],3],["gt_Y","trigger",[],4]]}});
        let names = unique_triggers(&tree).unwrap();
        assert_eq!(names, Names::from(["gt_Y".into()]));
        let vars = ByName::from([
            ("r".into(), "region".into()),
            ("t".into(), "trigger".into()),
        ]);
        let bad = verified(
            &vars,
            &json!({"r":[2,17],"t":["gt_X","gt_Y"]}),
            &[2],
            &names,
        );
        assert!(bad.areas.is_empty() && bad.triggers.is_empty());
        let good = verified(&vars, &json!({"r":[2,17,2],"t":["gt_Y"]}), &[17, 2], &names);
        assert_eq!(good.areas["r"], BTreeSet::from([2, 17]));
        assert_eq!(good.triggers["t"], names);
    }
}
