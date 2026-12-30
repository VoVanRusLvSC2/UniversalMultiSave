//! Match revealer declarations and sites before source edits. The standalone
//! rule bundles have independent cache identities from the worker parser.
use super::{input, invalid, literal, optional, Analysis, Session};
use crate::{Failure, Scalar};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use ums_galaxy::{
    inventory::policy::Field,
    vision::{
        fixed,
        hooks::Site,
        proofs::{self, Candidates, Proof},
    },
};
mod bind;
mod project;
pub use bind::{Binding, Input};
pub use project::{Patch, Project};

fn sites(value: Value) -> Result<Option<Vec<Site>>, Failure> {
    serde_json::from_value(value).map_err(|e| Failure::Query(e.to_string()))
}

pub enum Check<'a> {
    Original,
    Lowered(&'a [String]),
    Whole(&'a [String]),
}

impl Analysis<'_> {
    /// One ambiguous declaration or stale offset invalidates every component.
    /// Publishing only part of the call set would lose camera updates on load.
    pub fn camera_bounds(
        &mut self,
        units: Vec<String>,
    ) -> Result<Option<(Vec<String>, usize)>, Failure> {
        use ums_galaxy::vision::camera;
        let Some(anchor) = units.first().and_then(|code| camera::native_header(code)) else {
            return Ok(None);
        };
        let mut output = Vec::with_capacity(units.len());
        let mut count = 0;
        for (i, src) in units.into_iter().enumerate() {
            if src.contains("UMS49_Camera") || src.contains("ums49Camera") {
                return Ok(None);
            }
            let positions = if src.contains("CameraSetBounds") {
                let tree = self.project_tree(&src)?;
                let errors = tree["errors"]
                    .as_array()
                    .ok_or_else(|| invalid("Missing camera diagnostics"))?;
                let functions = tree["functions"]
                    .as_array()
                    .ok_or_else(|| invalid("Missing camera functions"))?;
                if !errors.is_empty() || functions.iter().any(|f| f[2] == "CameraSetBounds") {
                    return Ok(None);
                }
                let Some(found) =
                    sites(self.calls(src.clone(), vec!["CameraSetBounds".into()], false)?)?
                else {
                    return Ok(None);
                };
                found
            } else {
                vec![]
            };
            count += positions.len();
            if i != 0 && positions.is_empty() {
                output.push(src);
                continue;
            }
            let Some(code) = camera::instrument(&src, positions, (i == 0).then_some(anchor)) else {
                return Ok(None);
            };
            output.push(code);
        }
        Ok((count > 0).then_some((output, count)))
    }

    fn standalone(&self, role: &str, method: &str, args: &[Scalar]) -> Result<String, Failure> {
        let bundle = self.frontend.bundle(role).map_err(Failure::Query)?;
        optional(Session::new(bundle, false).query(self.cache, self.policy, method, args)?)?
            .ok_or_else(|| invalid("Missing vision analysis result"))
    }

    pub fn named_vision(
        &self,
        source: String,
        labels: Vec<String>,
    ) -> Result<Vec<(String, Vec<String>)>, Failure> {
        if labels.is_empty()
            || !source.contains("VisRevealerCreate")
            || !source.contains("RegionFromName")
        {
            return Ok(vec![]);
        }
        let raw = self.standalone(
            "vision_grid",
            "umsVisionGrid",
            &[
                Scalar::Text(input(source)),
                Scalar::Text(literal(&json!(labels))),
            ],
        )?;
        serde_json::from_str(&raw).map_err(|e| Failure::Query(e.to_string()))
    }

    fn vision_ids(
        &self,
        source: String,
        keys: &[String],
        options: [bool; 4],
    ) -> Result<String, Failure> {
        let mut args = vec![
            Scalar::Text(input(source)),
            Scalar::Text(literal(&json!(keys))),
        ];
        args.extend(options.map(Scalar::Boolean));
        self.standalone("vision_id", "umsVisionIds", &args)
    }

    pub fn fixed_vision(
        &self,
        source: String,
        fields: &[Field],
        complete: bool,
    ) -> Result<fixed::Fixed, Failure> {
        let keys = fixed::candidates(fields);
        if keys.is_empty() {
            return Ok(vec![]);
        }
        let raw = self.vision_ids(source, &keys, [false, false, false, true])?;
        let results: Vec<fixed::Factory> =
            serde_json::from_str(&raw).map_err(|e| Failure::Query(e.to_string()))?;
        let recipes = fixed::resolve(fields, &results);
        if complete
            && fields
                .iter()
                .any(|f| !recipes.iter().any(|(path, _)| path == &f.path))
        {
            return Ok(vec![]);
        }
        Ok(recipes)
    }

    fn operations(&mut self, source: &str) -> Result<Option<Vec<String>>, Failure> {
        let names = [
            "VisRevealerCreate",
            "VisRevealerLastCreated",
            "VisRevealerDestroy",
            "VisRevealerEnable",
        ]
        .map(String::from);
        Ok(sites(self.calls(source.into(), names.to_vec(), false)?)?
            .map(|items| items.into_iter().map(|s| s.2).collect()))
    }

    pub fn vision_rules(
        &mut self,
        source: &str,
        fields: &[Field],
        ids: &[i32],
        motion: &[i32],
        check: Check<'_>,
    ) -> Result<Vec<Proof>, Failure> {
        let whole = matches!(check, Check::Whole(_));
        if !source.contains("VisRevealerLastCreated")
            || !(whole
                || source.contains("RegionEntireMap")
                || (!ids.is_empty() && source.contains("RegionFromId")))
        {
            return Ok(vec![]);
        }
        let candidates = Candidates::new(fields);
        if candidates.keys.is_empty() {
            return Ok(vec![]);
        }
        let covered = !whole && !ids.is_empty() && ids.iter().all(|id| motion.contains(id));
        let decode = |s: &str| {
            serde_json::from_str::<Vec<Value>>(s).map_err(|e| Failure::Query(e.to_string()))
        };
        let initial = decode(&self.vision_ids(
            source.into(),
            &candidates.keys,
            [covered, whole, false, false],
        )?)?;
        if let Check::Whole(parts) = check {
            let before = candidates.trace(&initial);
            if before.is_empty() {
                return Ok(vec![]);
            }
            let keys = before
                .iter()
                .map(|trace| trace.key.clone())
                .collect::<Vec<_>>();
            let after =
                decode(&self.vision_ids(parts.join("\n"), &keys, [false, true, true, false])?)?;
            return Ok(proofs::matching(before, &candidates.trace(&after)));
        }
        let proved = candidates.placed(ids, &initial);
        if proved.is_empty() {
            return Ok(proved);
        }
        if let Check::Lowered(parts) = check {
            let Some(before) = self.operations(source)? else {
                return Ok(vec![]);
            };
            // Lowering can move whole bodies across files. The original
            // cursor operations must still occur with the same multiplicities.
            let mut counts = BTreeMap::<String, usize>::new();
            for name in before {
                *counts.entry(name).or_default() += 1;
            }
            for part in parts {
                let Some(after) = self.operations(part)? else {
                    return Ok(vec![]);
                };
                for name in after {
                    let Some(n) = counts.get_mut(&name) else {
                        return Ok(vec![]);
                    };
                    if *n == 0 {
                        return Ok(vec![]);
                    }
                    *n -= 1;
                }
            }
            if counts.values().any(|n| *n != 0) {
                return Ok(vec![]);
            }
        }
        Ok(proved)
    }
}
