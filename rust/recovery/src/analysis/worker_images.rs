//! A direct worker-owned destroy can be reversed without replaying the
//! callback only if both the image and its surviving host have one writer.
use super::{input, Analysis, Failure, Scalar};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use ums_galaxy::{keys::binding_key, positions::Positions, source::ScalarText};

type Recipes = BTreeMap<String, (String, String)>;
type Site = (usize, usize, usize, String, String);
type DropSite = (String, i64, usize);

impl Analysis<'_> {
    pub fn worker_images(
        &mut self,
        script: &mut String,
        code: &str,
        imports: &[(String, String)],
    ) -> Result<Recipes, Failure> {
        self.worker_image_fallbacks(script, code, imports, &[])
    }

    pub fn worker_image_fallbacks(
        &mut self,
        script: &mut String,
        code: &str,
        imports: &[(String, String)],
        factories: &[ums_galaxy::inventory::factories::Constructor],
    ) -> Result<Recipes, Failure> {
        if !script.contains("libNtve_gf_CreateDialogItemImage")
            || !script.contains("DialogControlDestroy")
        {
            return Ok(Recipes::new());
        }
        let source = input(script.clone());
        let local = self.result("umsWorkerImages", &[Scalar::Text(source.clone())])?;
        if !local["sites"].as_array().is_some_and(|s| !s.is_empty()) {
            return Ok(Recipes::new());
        }
        let mut other = code.to_owned();
        for (_, text) in imports {
            other.push('\n');
            other.push_str(text);
        }
        let external = self.result("umsWorkerImages", &[Scalar::Text(input(other))])?;
        if external.is_null() {
            return Ok(Recipes::new());
        }
        let registered = factories
            .iter()
            .map(|(slot, (host, _))| (slot.as_str(), host.as_str()))
            .collect();
        rewrite(script, &source, local, external, &registered)
    }
}

fn rewrite(
    script: &mut String,
    source: &str,
    mut local: Value,
    mut external: Value,
    registered: &HashMap<&str, &str>,
) -> Result<Recipes, Failure> {
    let bad = |e: serde_json::Error| Failure::Query(e.to_string());
    let sites: Vec<Site> = serde_json::from_value(local["sites"].take()).map_err(bad)?;
    let mut hidden = HashSet::<String>::new();
    let mut writes = HashMap::<String, Vec<String>>::new();
    let mut drops = HashMap::<String, Vec<(i64, usize)>>::new();
    for (outside, facts) in [(false, &mut local), (true, &mut external)] {
        hidden.extend(serde_json::from_value::<Vec<String>>(facts["hidden"].take()).map_err(bad)?);
        let assignments: Vec<(String, String)> =
            serde_json::from_value(facts["writes"].take()).map_err(bad)?;
        for (name, value) in assignments {
            writes.entry(name).or_default().push(value);
        }
        let releases: Vec<DropSite> = serde_json::from_value(facts["drops"].take()).map_err(bad)?;
        for (name, start, end) in releases {
            drops
                .entry(name)
                .or_default()
                .push((if outside { -1 } else { start }, end));
        }
    }
    let mut recipes = Recipes::new();
    if [
        "Color",
        "StringToText",
        "DialogControlLastCreated",
        "DialogLastCreated",
        "DialogControlDestroy",
        "libNtve_gf_CreateDialogItemImage",
    ]
    .iter()
    .any(|name| hidden.contains(*name))
    {
        return Ok(recipes);
    }
    let unique = |name: &str, getter: &str, invalid: &str| {
        !hidden.contains(name)
            && writes.get(name).is_some_and(|values| {
                values
                    .iter()
                    .map(|s| s.strip_prefix("UMSL47_").unwrap_or(s))
                    .filter(|&s| s != invalid)
                    .eq([getter])
            })
    };
    let positions = Positions::new(source);
    let view = ScalarText::new(script);
    let count = script.chars().count();
    let byte = |offset: usize| {
        let i = positions.scalar(offset);
        if i > count || positions.scalar(offset.saturating_add(1)) == i {
            return Err(Failure::InvalidPlan("Invalid worker image offset".into()));
        }
        Ok(view.slice(0, i).len())
    };
    let mut patches = vec![];
    for (start, end, bound, field, parent) in sites {
        if !unique(
            &field,
            "DialogControlLastCreated()",
            "c_invalidDialogControlId",
        ) || !unique(&parent, "DialogLastCreated()", "c_invalidDialogId")
            || drops.contains_key(&parent)
        {
            continue;
        }
        let Some(hits) = drops.get(&field) else {
            continue;
        };
        if hits.iter().any(|(left, _)| *left < 0) {
            continue;
        }
        // The registry already instruments creation and destruction. A
        // second owner would clear the field and the key on the same drop.
        if let Some(owner) = registered.get(field.as_str()) {
            if *owner != parent {
                return Err(Failure::InvalidPlan(format!(
                    "Conflicting worker image parent for {field}"
                )));
            }
            continue;
        }
        let (a, b, c) = (byte(start)?, byte(end)?, byte(bound)?);
        if a >= b || b >= c {
            return Err(Failure::InvalidPlan("Invalid image assignment".into()));
        }
        let key = binding_key(&field, "Control");
        let raw = &script[a..b];
        let create = format!("UMSX_{}", raw.strip_prefix("UMSX_").unwrap_or(raw));
        patches.push((a, b, create.clone()));
        patches.push((c, c, format!(r#" UMSX_Key("{key}",0,{field});"#)));
        for &(left, right) in hits {
            let (l, r) = (byte(left as usize)?, byte(right)?);
            let statement = script
                .get(l..r)
                .ok_or_else(|| Failure::InvalidPlan("Invalid image release".into()))?;
            patches.push((
                l,
                r,
                format!(
                    r#"{{ {statement} UMSX_Key("{key}",0,0); {field}=c_invalidDialogControlId; }}"#
                ),
            ));
        }
        recipes.insert(field, (parent, create));
    }
    patches.sort_unstable_by_key(|r| (r.0, r.1));
    if patches.windows(2).any(|p| p[0].1 > p[1].0) {
        return Err(Failure::InvalidPlan(
            "Overlapping worker image claims".into(),
        ));
    }
    for (a, b, text) in patches.into_iter().rev() {
        script.replace_range(a..b, &text);
    }
    Ok(recipes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{tests::frontend, Cache, Policy, Session};

    #[test]
    fn only_a_unique_literal_image_on_a_surviving_host_can_rebind() {
        let api = frontend();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut ast = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let code = "int gv_parent; int gv_icon; void Init(){gv_parent=DialogLastCreated();}";
        let runtime = r#"void Run(){ /* 💎 */
            libNtve_gf_CreateDialogItemImage(gv_parent,32,32,c_anchorTop,0,0,false,"icon",c_imageTypeNormal,Color(1,2,3),100,false);
            gv_icon=DialogControlLastCreated();
            if (true) { DialogControlDestroy(gv_icon); }
            else { DialogControlDestroy(gv_icon); }
        }"#;
        for host in ["gv_parent", "other"] {
            let mut original = runtime.to_owned();
            let registered = [("gv_icon".into(), (host.into(), "recipe".into()))];
            let result = ast.worker_image_fallbacks(&mut original, code, &[], &registered);
            if host == "gv_parent" {
                assert!(result.unwrap().is_empty());
            } else {
                assert!(result.is_err());
            }
            assert_eq!(original, runtime);
        }
        let mut good = runtime.to_owned();
        let plan = ast.worker_images(&mut good, code, &[]).unwrap();
        assert_eq!(plan["gv_icon"].0, "gv_parent");
        assert!(good.contains("UMSX_libNtve_gf_CreateDialogItemImage("));
        assert_eq!(good.matches("UMSX_Key(").count(), 3);
        assert_eq!(
            good.matches("gv_icon=c_invalidDialogControlId; }").count(),
            2
        );
        for action in [
            "gv_icon=42;",
            "DialogDestroy(gv_parent);",
            "DialogControlDestroy(gv_icon);",
            "DialogDestroyAll();",
            "int gv_icon;",
        ] {
            let mut original = runtime.to_owned();
            let files = [("lib".into(), format!("void Other(){{{action}}}"))];
            assert!(
                ast.worker_images(&mut original, code, &files)
                    .unwrap()
                    .is_empty(),
                "{action}"
            );
            assert_eq!(original, runtime);
        }
        let mut dynamic = runtime.replace("32,32", "Width(),32");
        assert!(ast
            .worker_images(&mut dynamic, code, &[])
            .unwrap()
            .is_empty());
    }
}
