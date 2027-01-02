//! A region alias saves a stable placement ordinal and a separate origin
//! witness. Never certify a provider without checking all map consumers.
pub(super) mod cuts;
mod vacant;
use super::{Analysis, Failure};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use ums_galaxy::{
    inventory::projection::alias_notes,
    transfer::{Names, Phase, Plan},
};
pub(super) use vacant::vacant;

#[derive(Default)]
pub(super) struct Candidates {
    pub providers: Vec<String>,
    pub targets: BTreeMap<String, Vec<i32>>,
}

impl Candidates {
    pub fn compile(
        mut self,
        ast: &mut Analysis<'_>,
        scripts: &[String],
        placed: &[i32],
        local: &Names,
    ) -> Result<(Value, Names), Failure> {
        self.targets
            .retain(|name, ids| !local.contains(name) && !ids.is_empty());
        let mut steps = vec![];
        let mut report = vec![];
        let mut refs = BTreeMap::new();
        if !self.targets.is_empty() && !self.providers.is_empty() {
            self.providers.extend_from_slice(scripts);
            let proven = ast.read_only_areas(self.providers, self.targets.clone(), placed)?;
            let mut plan = Plan {
                expanded: true,
                ..Default::default()
            };
            for path in proven {
                let ids = self.targets[&path]
                    .iter()
                    .map(i32::to_string)
                    .collect::<Vec<_>>();
                plan.static_refs.insert(path.clone(), ids.clone());
                plan.area_aliases.insert(path.clone());
                let mut phases = vec![];
                for phase in [Phase::Refresh, Phase::Save, Phase::Restore] {
                    let row = plan
                        .row(&path, "region", vec![], phase)
                        .map_err(Failure::InvalidPlan)?;
                    if phase == Phase::Refresh {
                        phases.push(json!([row.key_line, "", []]));
                        continue;
                    }
                    let action = plan
                        .handle(&row)
                        .map_err(Failure::InvalidPlan)?
                        .ok_or_else(|| Failure::InvalidPlan(format!("No area codec for {path}")))?;
                    phases.push(json!([row.key_line, action.code, action.checks]));
                }
                steps.push(json!([path, [], phases]));
                report.extend(alias_notes(&path, &ids));
                refs.insert(path, ids);
            }
        }
        let aliases = refs.keys().cloned().collect();
        Ok((
            json!({"staticRefs":refs,"steps":steps,"report":report}),
            aliases,
        ))
    }
}

use ums_galaxy::inventory::{
    lifetime::{Handles, Storage},
    policy::{Declarations, Field, Widgets},
    region_keys::Keys,
    regions::{Regions, Role},
    shapes,
};
use ums_galaxy::transfer::{region_helpers, router::Router};
use ums_recovery::analysis::region_origins::Regions as Origins;

pub(super) struct Witness {
    sites: usize,
    vision: bool,
}

/// An unlisted placement cannot prove which constructor supplied the current
/// value. Only instrument a unique component, after all worker rewrites.
pub(super) fn witnesses(
    ast: &mut Analysis<'_>,
    origins: &Origins,
    fields: &[Field],
    vision: bool,
    source: &str,
    output: &mut super::expanded::Output,
    includes: &mut [(String, String)],
) -> Result<BTreeMap<String, Witness>, Failure> {
    use ums_galaxy::{keys::binding_key, transfer::publications};
    let mut counts = BTreeMap::new();
    for (path, (_, effects, missing)) in &origins.rectangles {
        if missing.is_empty()
            || path.contains('.')
            || !fields.iter().any(|f| f.path == *path && f.axes.is_empty())
        {
            continue;
        }
        let key = binding_key(path, "region");
        let reserved = [
            format!("UMSF50_RecordRect{key}"),
            format!("umsf50Rectangle{key}"),
        ];
        if std::iter::once(&output.code)
            .chain([&output.runtime.frames.script])
            .chain(includes.iter().map(|(_, text)| text))
            .any(|text| reserved.iter().any(|name| text.contains(name)))
        {
            continue;
        }
        let owners = includes
            .iter()
            .enumerate()
            .filter(|(_, (_, body))| body.contains(path))
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        let (index, body) = match owners.as_slice() {
            [] => (None, &output.code),
            [i] => (Some(*i), &includes[*i].1),
            _ => continue,
        };
        // A GUI action can move a constructor out of the map and into
        // the generated workers. Match the complete executable against
        // the original count, retaining one declaration in the map.
        let workers = if index.is_none() {
            output.runtime.frames.script.as_str()
        } else {
            ""
        };
        let joined;
        let executable = if workers.contains(path) {
            joined = format!("{body}\n{workers}");
            &joined
        } else {
            body
        };
        let edits = ast.rectangles(source, executable, path, Default::default())?;
        if edits.is_empty() {
            continue;
        }
        let count = edits.len();
        let declarations = publications::Declarations {
            rectangles: vec![reserved[0].clone()],
            ..Default::default()
        };
        let (mut changed, mut rendered_workers) =
            publications::render(body, workers, edits, &declarations)
                .map_err(Failure::InvalidPlan)?;
        let linked = vision
            && effects.iter().any(|e| e == "VisRevealerCreate/2/1")
            && !std::iter::once(&output.code)
                .chain([&output.runtime.frames.script])
                .chain(includes.iter().map(|(_, text)| text))
                .any(|s| s.contains(&format!("UMSF50_VisionRect{key}")))
            // The observer header follows the map declarations in a
            // generated action module, or lives in the owning include.
            && (region_helpers::vision::bind(&mut changed, path)
                || region_helpers::vision::bind(&mut rendered_workers, path));
        if let Some(i) = index {
            super::replace_include(includes, &mut output.files, i, changed)?;
        } else {
            output.code = changed;
            output.runtime.frames.script = rendered_workers;
        }
        counts.insert(
            path.clone(),
            Witness {
                sites: count,
                vision: linked,
            },
        );
    }
    Ok(counts)
}

pub(super) struct Fields<'a> {
    pub cuts: BTreeMap<String, cuts::Cuts>,
    pub invalid_calls: Names,
    pub missing_lookups: Names,
    pub witnesses: BTreeMap<String, Witness>,
    pub aliases: Names,
    pub origins: &'a Origins,
    pub placed: &'a [i32],
    pub unions: Names,
    pub includes: &'a Names,
    pub declarations: &'a Declarations,
    pub lifetime: Handles,
}

impl Fields<'_> {
    pub fn compile(self, fields: Vec<Field>) -> Result<(Value, Plan), String> {
        let o = self.origins;
        let keys = Keys::new(self.placed.to_vec(), o.startup.clone())?;
        let mutable = o.moving.iter().cloned().collect();
        let owners = keys.owners(&self.unions, &mutable, o.arguments.clone());
        let strings = |ids: &[i32]| ids.iter().map(i32::to_string).collect::<Vec<_>>();
        let facts = Regions {
            unions: self.unions,
            shapes: o.private.clone().into_iter().collect(),
            startup: owners.startup.keys().cloned().collect(),
            batches: owners.batches,
            mixed: o
                .rectangles
                .iter()
                .filter(|(_, r)| r.2.is_empty())
                .map(|(path, (ids, effects, _))| {
                    (
                        path.clone(),
                        (
                            ids.iter().map(ToString::to_string).collect(),
                            effects.clone(),
                        ),
                    )
                })
                .collect(),
            candidates: o
                .rectangles
                .iter()
                .filter(|(_, r)| !r.2.is_empty())
                .map(|(p, _)| p.clone())
                .collect(),
            mutable,
            sources: owners
                .sources
                .iter()
                .map(|(path, (source, ids))| (path.clone(), (source.clone(), strings(ids))))
                .collect(),
            placed: o.placed.iter().cloned().collect(),
            has_ids: !self.placed.is_empty(),
            ..Default::default()
        };
        let widgets = Widgets {
            include_names: self.includes.clone(),
            ..Default::default()
        };
        let mut plan = Plan {
            expanded: true,
            bindings: ["region".into()].into(),
            startup_fields: facts.startup.clone(),
            ..Default::default()
        };
        let mut report = vec![];
        let mut available = Names::new();
        let mut vision = Vec::new();
        let mut rows = vec![];
        for field in fields {
            // The external provider already emitted the ordinal and origin witness.
            // A second, generic region write would overwrite that same bank key.
            if self.aliases.contains(&field.path) {
                continue;
            }
            let path = field.path.clone();
            if let Some(cut) = self.cuts.get(&path) {
                let recipe = format!("Cuts52:{}:{}", cut.id, cut.radius);
                report.push(format!(
                    "RegionCuts52\t{path}\t{}\t{}\t{}",
                    cut.id, cut.radius, cut.lookups
                ));
                report.push(format!("Supported\tregion\t{path}\tPrivate placed copy with ordered circular exclusions. Direct references routed together. Capture rejects untracked changes or more than 512 cuts."));
                plan.geometries.insert(path, recipe);
                rows.push(field);
                continue;
            }
            if let Some(life) =
                self.lifetime
                    .select(self.declarations, &widgets, &field, "region", false)
            {
                if life.storage != Storage::Absent {
                    return Err(format!("Unexpected region lifetime for {path}"));
                }
                let mut notes = life.notes;
                if self.missing_lookups.contains(&path) {
                    notes=vec![format!("Supported\tregion\t{path}\tAST invariant null. RegionFromId(0) has no placement in the manifest. Null required at capture and preflight, marker checked on restore. Original null reads may raise trigger errors.")];
                }
                if self.invalid_calls.contains(&path) {
                    for line in &mut notes {
                        line.push_str(" Warning. The original RegionAddRegion call receives a null destination and can raise a trigger error. The call is preserved.");
                    }
                }
                plan.absent.insert(path);
                report.extend(notes);
                rows.push(field);
                continue;
            }
            let mut decision = facts
                .select(&field, "region")
                .ok_or_else(|| format!("Missing region policy for {path}"))?;
            if decision.probe {
                if let Some(witness) = self.witnesses.get(&path) {
                    let count = witness.sites;
                    let (ids, effects, missing) = &o.rectangles[&path];
                    let mut effects = effects.clone();
                    effects.push("UnlistedOrigin".into());
                    decision = ums_galaxy::inventory::regions::rectangle(
                        &path,
                        &ids.iter().map(ToString::to_string).collect::<Vec<_>>(),
                        &effects,
                    );
                    let absent = missing
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(",");
                    report.push(format!("RectangleWitness50\t{path}\t{count}\t{absent}"));
                    if witness.vision {
                        vision.push(region_helpers::vision::definition(&path));
                        report.push(format!("RectangleVision50\t{path}"));
                    }
                }
            }
            report.extend(decision.notes);
            match decision.role {
                Role::Private(form) | Role::Mixed(form) => {
                    plan.geometries.insert(path, form);
                }
                Role::Placed => {
                    plan.placed_fields.insert(path);
                }
                Role::Argument => {
                    plan.region_args.insert(
                        path.clone(),
                        owners.sources[&path]
                            .1
                            .iter()
                            .copied()
                            .map(i64::from)
                            .collect(),
                    );
                }
                Role::Dynamic => {
                    available.insert(path);
                }
                // A shared union is rebuilt exactly once by the listener schedule.
                Role::Bound if facts.unions.contains(&path) => continue,
                Role::Bound => {}
                Role::Identity => return Err(format!("Unexpected region identity for {path}")),
            }
            rows.push(field);
        }
        let mut scopes = std::collections::HashMap::new();
        for (path, ids) in &o.scope {
            let ids = ids
                .iter()
                .map(|&id| i32::try_from(id))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| format!("Invalid scope ID for {path}"))?;
            scopes.insert(path.clone(), ids);
        }
        let pending = shapes::pending(&report, &available)?;
        let (width, claims) = shapes::bind(&rows, available, &scopes, o.families.clone());
        for claim in claims {
            report[pending[&claim.path]] = claim.verdict;
            report.push(claim.evidence);
            plan.geometries.insert(claim.path, claim.recipe);
        }
        let mut helpers = region_helpers::emit(
            plan.geometries.clone().into_iter().collect(),
            width,
            self.witnesses.into_keys().collect(),
        )?;
        helpers.extend(vision);
        let steps = super::values::steps(rows, &plan, &Router::default())?;
        let unions = facts
            .unions
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        Ok((
            json!({"steps":steps,"report":report,"helpers":helpers,"unions":unions,
            "fields":keys.fields(),"waits":keys.waits()}),
            plan,
        ))
    }
}

/// Report every owner, including delegated union listeners and imported aliases.
/// Preserve the distinction between emitting a transfer and verifying its effects.
pub(super) fn summary(fields: &Value, aliases: &Value) -> Value {
    let mut rows = Vec::new();
    let mut issues = Vec::new();
    for payload in [fields, aliases] {
        for note in payload["report"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let mut parts = note.splitn(4, '\t');
            if let (
                Some(status @ ("Supported" | "Partial" | "Unsupported" | "Blocked")),
                Some("region"),
                Some(path),
                Some(detail),
            ) = (parts.next(), parts.next(), parts.next(), parts.next())
            {
                rows.push((path, format!("Region · {status}")));
                if status != "Supported" {
                    issues.push(format!("{path} · {detail}"));
                }
            }
        }
    }
    json!({"rows":rows,"issues":issues})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rectangle_witnesses_follow_actions_moved_to_workers() {
        use crate::coverage::{frontend, Compiler};
        use crate::gui::{assembly, expanded, runtime};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let tools = frontend(&root).unwrap();
        let mut compiler = Compiler::new(&tools).unwrap();
        let mut ast = Analysis {
            frontend: &tools,
            worker: &mut compiler.worker,
            cache: &compiler.cache,
            policy: ums_recovery::query::Policy::Memory,
        };
        let mut origins = Origins::default();
        origins.rectangles.insert(
            "grid".into(),
            (vec![7], vec!["VisRevealerCreate/2/1".into()], vec![8]),
        );
        let fields = [Field {
            path: "grid".into(),
            kind: "region".into(),
            axes: vec![],
        }];
        let source = "region grid; void Make(){grid=RegionFromId(8);grid=RegionRect(1,2,3,4);VisRevealerCreate(1,grid);}";
        let map = "region grid; // зона\nvoid Init(){grid=RegionFromId(8);}";
        for (worker, valid) in [
            ("void Action(){grid=UMSR47_RegionRect(1,2,3,4);}", true),
            (
                "void Action(){grid=RegionRect(1,2,3,4);grid=RegionRect(1,2,3,4);}",
                false,
            ),
            (
                "void Action(){region grid;grid=RegionRect(1,2,3,4);}",
                false,
            ),
            ("void Action(){grid=null;}", false),
        ] {
            let worker = format!("int UMSR47_Recipe(region area) {{\n    return 0;\n}}\nregion UMSR47_Placed(int recipe) {{ return null; }}\n{worker}");
            let mut out = expanded::Output {
                xml: String::new(),
                edits: vec![],
                code: map.into(),
                files: vec![],
                routes: Default::default(),
                receipts: vec![],
                notes: vec![],
                runtime: assembly::ResultSet {
                    owners: vec![],
                    frames: runtime::Published {
                        workers: vec![],
                        script: worker.clone(),
                        notes: vec![],
                        screen: None,
                        sites: Default::default(),
                    },
                },
            };
            let result =
                witnesses(&mut ast, &origins, &fields, true, source, &mut out, &mut []).unwrap();
            if valid {
                assert_eq!(result["grid"].sites, 1);
                assert!(result["grid"].vision);
                assert_eq!(
                    out.runtime
                        .frames
                        .script
                        .matches("UMSF50_VisionRect")
                        .count(),
                    2
                );
                assert_eq!(out.code.matches("UMSF50_RecordRect").count(), 1);
                assert!(out.code.ends_with(map));
                assert!(out.runtime.frames.script.contains("grid=UMSF50_RecordRect"));
                assert!(out
                    .runtime
                    .frames
                    .script
                    .ends_with("(UMSR47_RegionRect(1,2,3,4));}"));
            } else {
                assert!(result.is_empty());
                assert_eq!(out.code, map);
                assert_eq!(out.runtime.frames.script, worker);
            }
        }
    }

    fn compile(origins: Origins, paths: &[&str]) -> Result<Value, String> {
        Fields {
            cuts: BTreeMap::new(),
            invalid_calls: ["gv_state.empty".into()].into(),
            missing_lookups: Default::default(),
            witnesses: Default::default(),
            aliases: ["provided".into()].into(),
            origins: &origins,
            placed: &[7],
            unions: Names::new(),
            includes: &Names::new(),
            declarations: &Declarations::default(),
            lifetime: Handles {
                reset: [("gv_state.empty".into(), "region".into())].into(),
                empty: [("vacant".to_string(), "region".to_string())].into(),
                ..Default::default()
            },
        }
        .compile(
            paths
                .iter()
                .map(|p| Field {
                    path: p.to_string(),
                    kind: "region".into(),
                    axes: vec![],
                })
                .collect(),
        )
        .map(|(artifact, _)| artifact)
    }

    #[test]
    fn warn_when_a_null_handle_is_passed_to_a_mutator() {
        let data = compile(Origins::default(), &["gv_state.empty", "vacant"]).unwrap();
        let report = data["report"].as_array().unwrap();
        assert_eq!(report.len(), 2);
        assert!(report[0].as_str().unwrap().contains("RegionAddRegion"));
        assert!(!report[1].as_str().unwrap().contains("RegionAddRegion"));
        assert_eq!(data["steps"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn null_marker_does_not_inherit_the_map_identity_codec() {
        let mut o = Origins::default();
        o.placed.insert("placed".into());
        let data = compile(o, &["vacant", "provided", "placed"]).unwrap();
        let rows = data["steps"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert!(data["report"][0]
            .as_str()
            .unwrap()
            .contains("AST invariant null"));
        assert!(data["report"][1]
            .as_str()
            .unwrap()
            .contains("Manifest-only"));
        for row in rows {
            assert!(!row[2][0][1].as_str().unwrap().is_empty());
            assert!(!row[2][1][0].as_str().unwrap().is_empty());
        }
    }

    #[test]
    fn scope_claim_never_certifies_an_unrelated_rectangle() {
        let mut o = Origins::default();
        o.scope.insert("scope".into(), vec![7]);
        o.rectangles
            .insert("bounds".into(), (vec![7], vec!["external".into()], vec![]));
        let data = compile(o, &["bounds", "scope"]).unwrap();
        let notes = data["report"].as_array().unwrap();
        assert!(notes
            .iter()
            .any(|l| l.as_str().unwrap().starts_with("Partial\tregion\tbounds\t")));
        assert!(notes.iter().any(|l| l
            .as_str()
            .unwrap()
            .starts_with("Supported\tregion\tscope\tRead-only")));
        assert_eq!(data["steps"].as_array().unwrap().len(), 2);
        let ui = summary(
            &data,
            &json!({"report":["Supported\tregion\talias\tplaced"]}),
        );
        assert_eq!(ui["rows"].as_array().unwrap().len(), 3);
        assert_eq!(ui["issues"].as_array().unwrap().len(), 1);
    }
}
