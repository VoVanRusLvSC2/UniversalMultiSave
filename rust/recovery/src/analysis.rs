//! Source queries for the compiler. All input is Galaxy data. SDK bundles
//! are loaded by Frontend and never selected from a map-provided path.
use crate::{
    frontend::{literal, Frontend},
    parse::{decode, input},
    query::{Cache, Policy, Session},
    Failure, Scalar,
};
use serde_json::{json, Value};
use ums_galaxy::{
    positions::{self, Positions},
    recovery,
};
mod actors;
pub mod callbacks;
pub mod compile;
pub mod cursors;
mod declarations;
mod doodads;
mod events;
pub mod factories;
pub mod finish;
mod geometry;
mod grids;
mod handoff;
pub mod images;
pub mod imports;
mod labels;
pub mod library_observers;
mod literals;
pub mod markers;
pub mod objects;
mod observers;
pub mod panels;
pub mod publication;
pub mod readers;
pub mod region_diagnostics;
pub mod region_origins;
pub mod regions;
mod rewind;
mod runtime;
mod scope;
mod selectors;
mod tables;
mod user_fields;
pub mod windows;
pub use runtime::PublishedUi;
mod dialog_builders;
pub mod private_widgets;
pub mod sight;
pub mod triggers;
mod visual;
pub(crate) mod widget_rows;
mod widget_types;
pub mod worker;
mod worker_images;

pub struct Analysis<'a> {
    pub frontend: &'a Frontend,
    pub worker: &'a mut Session,
    pub cache: &'a Cache,
    pub policy: Policy<'a>,
}

fn invalid(message: &str) -> Failure {
    Failure::Query(message.into())
}
fn optional(result: Scalar) -> Result<Option<String>, Failure> {
    match result {
        Scalar::Null => Ok(None),
        Scalar::Text(s) => Ok(Some(s)),
        _ => Err(invalid("Expected a serialized Recovery result")),
    }
}

impl Analysis<'_> {
    fn request(&mut self, method: &str, args: &[Scalar]) -> Result<Option<String>, Failure> {
        optional(self.worker.analyze(self.cache, self.policy, method, args)?)
    }

    /// Recovery rejects shadowed natives, ambiguous last-created getters and
    /// helper calls with nonliteral arguments before exposing a constructor.
    pub fn owned_images(&mut self, source: &str, guard: &str) -> Result<Value, Failure> {
        self.result(
            "umsImageBuilders",
            &[
                Scalar::Text(input(source.to_owned())),
                Scalar::Boolean(true),
                Scalar::Text(guard.trim().to_owned()),
            ],
        )
    }

    pub fn native_names(&self) -> impl Iterator<Item = &str> {
        self.frontend.native_names()
    }

    pub fn catalog_sites(
        &mut self,
        source: &str,
        writers: &[&str],
    ) -> Result<Option<String>, Failure> {
        if !writers.iter().any(|name| source.contains(name)) {
            return Ok(Some("[]".into()));
        }
        let mut names: Vec<_> = writers
            .iter()
            .flat_map(|name| [name.to_string(), format!("UMSX_{name}")])
            .collect();
        names.sort();
        self.request(
            "umsCatalogTargets",
            &[
                Scalar::Text(input(source.to_owned())),
                Scalar::Text(json!(names).to_string()),
            ],
        )
    }
    fn result(&mut self, method: &str, args: &[Scalar]) -> Result<Value, Failure> {
        self.request(method, args)?
            .as_deref()
            .map_or(Ok(Value::Null), decode)
    }

    fn isolated(
        &self,
        role: &str,
        method: &str,
        source: String,
    ) -> Result<Option<String>, Failure> {
        let bundle = self.frontend.bundle(role).map_err(Failure::Query)?;
        optional(Session::new(bundle, false).query(
            self.cache,
            self.policy,
            method,
            &[Scalar::Text(source)],
        )?)
    }

    /// Access the actual closing brace, even if the SDK included trailing trivia.
    pub fn entry(&self, source: &str) -> Result<Option<(usize, usize, usize)>, Failure> {
        let masked = input(source.into());
        let positions = Positions::new(&masked);
        let Some(raw) = self.isolated("entry_point", "umsEntryPoint", masked)? else {
            return Ok(None);
        };
        let offsets = serde_json::from_str(&raw).map_err(|e| Failure::Query(e.to_string()))?;
        Ok(positions::entry_span(source, &positions, offsets))
    }

    pub fn scroll_targets(&self, actions: &str) -> Result<Vec<Vec<usize>>, Failure> {
        let prefix = "void Test(){\n";
        let masked = input(format!("{prefix}{actions}\n}}"));
        let positions = Positions::new(&masked);
        let raw = self
            .isolated("scroll_targets", "umsScrollTargets", masked)?
            .ok_or_else(|| invalid("Invalid scroll targets"))?;
        let rows: Vec<Vec<usize>> =
            serde_json::from_str(&raw).map_err(|e| Failure::Query(e.to_string()))?;
        let length = actions.chars().count();
        Ok(rows
            .into_iter()
            .filter_map(|row| {
                row.into_iter()
                    .map(|n| {
                        positions
                            .scalar(n)
                            .checked_sub(prefix.len())
                            .filter(|&p| p < length)
                    })
                    .collect()
            })
            .collect())
    }

    /// Recovery parses a GUI action body in a synthetic function first.
    /// Fallback to the complete file only for a syntax diagnostic.
    pub fn statements(&mut self, source: &str) -> Result<Vec<(usize, usize, String)>, Failure> {
        for (prefix, end) in [("void UMSFragment(){\n", "\n}"), ("", "")] {
            let masked = input(format!("{prefix}{source}{end}"));
            let positions = Positions::new(&masked);
            let Some(raw) = self.request("umsActionStatements", &[Scalar::Text(masked)])? else {
                continue;
            };
            let rows: Option<Vec<(usize, usize, String)>> =
                serde_json::from_str(&raw).map_err(|e| Failure::Query(e.to_string()))?;
            let Some(rows) = rows else { continue };
            let limit = source.chars().count();
            return rows
                .into_iter()
                .map(|(start, end, name)| {
                    let a = positions.scalar(start).checked_sub(prefix.len());
                    let b = positions.scalar(end).checked_sub(prefix.len());
                    match (a, b) {
                        (Some(a), Some(b)) if a <= b && b <= limit => Ok((a, b, name)),
                        _ => Err(invalid("Invalid statement span in Recovery")),
                    }
                })
                .collect();
        }
        Err(invalid("Invalid visual action syntax"))
    }

    pub fn calls(
        &mut self,
        source: String,
        mut names: Vec<String>,
        exclude_local: bool,
    ) -> Result<Value, Failure> {
        let masked = input(source);
        let positions = Positions::new(&masked);
        let rows = if masked.len() > 2_621_440 && masked.chars().count() > 2_621_440 {
            let bundle = self.frontend.bundle("call_sites").map_err(Failure::Query)?;
            let mut session = Session::new(bundle, true);
            session.set_memory(768 * crate::MIB);
            let facts = recovery::calls(
                &masked,
                names.into_iter().collect(),
                exclude_local,
                |part| {
                    optional(session.query(
                        self.cache,
                        self.policy,
                        "umsCallSites",
                        &[Scalar::Text(part.into()), Scalar::Null],
                    )?)?
                    .ok_or_else(|| invalid("Missing call site response"))
                },
            )
            .map_err(|e| match e {
                recovery::Error::Host(e) => e,
                recovery::Error::Invalid(msg) => Failure::Query(msg),
            })?;
            json!(facts)
        } else {
            names.sort();
            self.result(
                "umsCallSites",
                &[
                    Scalar::Text(masked),
                    Scalar::Text(literal(&json!(names))),
                    Scalar::Boolean(exclude_local),
                ],
            )?
        };
        Self::calls_in_source(&positions, rows)
    }

    fn calls_in_source(positions: &Positions, rows: Value) -> Result<Value, Failure> {
        if positions.identity() || rows.is_null() {
            return Ok(rows);
        }
        let mut tree = json!({"calls":rows});
        positions.tree(&mut tree).map_err(Failure::Query)?;
        Ok(tree["calls"].take())
    }

    pub fn vision(
        &mut self,
        source: String,
        placed: Value,
        anonymous: bool,
    ) -> Result<Value, Failure> {
        let (key, method) = if anonymous {
            ("VisRevealerCreate", "umsAnonymousVision")
        } else {
            ("VisRevealArea", "umsRevealDurations")
        };
        if !source.contains(key) {
            return Ok(json!([]));
        }
        let masked = input(source);
        let positions = Positions::new(&masked);
        let rows = self.result(
            method,
            &[Scalar::Text(masked), Scalar::Text(literal(&placed))],
        )?;
        Self::calls_in_source(&positions, rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    pub(super) fn frontend() -> Frontend {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let read = |name: &str| std::fs::read_to_string(root.join("catalog").join(name)).unwrap();
        Frontend::load(
            &root.join("frontend/recovery"),
            &read("sdk_types.json"),
            &read("signatures.json"),
        )
        .unwrap()
    }
    #[test]
    fn cursor_contracts_follow_nested_includes_and_reject_shadowed_leaves() {
        use super::cursors::{library, Graph};
        use ums_galaxy::transfer::Names;
        let api = frontend();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut ctx = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Disabled,
        };
        let script = r#"include "Outer"
        trigger start;
        int gv_panel;
        int gv_widget;
        bool Boot(bool check,bool run){
            DialogCreate(40,40,c_anchorCenter,0,0,false);
            gv_panel=DialogLastCreated();
            DialogControlCreate(gv_panel,c_triggerControlTypeButton);
            gv_widget=DialogControlLastCreated();
            Imported(null);
            return true;
        }
        void Init(){start=TriggerCreate("Boot"); TriggerAddEventMapInit(start);}"#;
        let mut graph = library(
            "Outer",
            &Names::new(),
            vec!["Imported".into()],
            vec![(-1, "Global".into()), (0, "InnerCall".into())],
        );
        graph.extend(library(
            "Inner",
            &Names::new(),
            vec!["InnerCall".into()],
            vec![(0, "UnitRemove".into())],
        ));
        assert_eq!(graph["Imported"].as_ref().unwrap().1, ["InnerCall"]);
        let providers = |args: &str| {
            vec![
                (
                    "Outer".into(),
                    "include \"Inner\"\nvoid Imported(unit u){InnerCall(u);}".into(),
                ),
                (
                    "Inner".into(),
                    format!("void InnerCall(unit u){{UnitRemove({args});}}"),
                ),
            ]
        };
        let required = std::collections::BTreeSet::from(["Imported/1".into()]);
        let mut prove = |code: &str, args: &str| {
            ctx.dialog_roots(code.into(), providers(args), required.clone(), false)
                .unwrap()
        };
        assert!(prove(script, "u").is_some());
        assert!(prove(script, "u,u").is_none());
        assert!(prove(&script.replace("bool run", "int run"), "u").is_none());

        let used = Names::from(["Imported".into()]);
        let mut link = |g: &Graph, blocked: Names| {
            ctx.cursor_contracts(script.into(), providers("u"), g, &blocked, &used)
                .unwrap()
        };
        let links = link(&graph, Names::new()).unwrap();
        assert!(links
            .report(&used)
            .unwrap()
            .contains(r#"["Imported","Outer",1]"#));
        assert!(link(&graph, Names::from(["InnerCall".into()])).is_none());
        let mut hidden = graph.clone();
        hidden.insert("InnerCall".into(), None);
        assert!(link(&hidden, Names::new()).is_none());
        let duplicates = library(
            "Third",
            &graph.keys().cloned().collect(),
            vec!["Imported".into()],
            vec![],
        );
        graph.extend(duplicates);
        assert!(link(&graph, Names::new()).is_none());
    }
    #[test]
    fn recursive_frame_allocations_are_committed_as_one_group() {
        use super::compile::{Children, Features, Frame, Source};
        use ums_galaxy::{
            effects::Effects,
            frames::{
                entry::Catalog,
                recursive::{HelpersIndex, Owners},
                MAX_OWNERS,
            },
        };
        let api = frontend();
        let data = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/ums_scenario/catalog/signatures.json");
        let catalog = Catalog::from_json(&std::fs::read_to_string(data).unwrap()).unwrap();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut ast = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let effects = Effects::catalog();
        let source = Source::new(String::new());
        let index = HelpersIndex::new(
            [(
                "Again".into(),
                (
                    "void".into(),
                    "int i".into(),
                    "Wait(1,c_timeGame); Again(i);".into(),
                ),
            )]
            .into(),
            Default::default(),
            Default::default(),
        );
        let build = |ids| Children {
            helpers: &index,
            owners: ids,
            partition: false,
            allow_doodads: true,
        };
        let frame = Frame {
            name: "",
            owner: MAX_OWNERS,
            source: &source,
            body: "// Actions\nAgain(Next()); Again(Next());",
            effects: &effects,
            catalog: &catalog,
            registry: None,
            readers: None,
            shapes: Default::default(),
            controls: Default::default(),
            bind: false,
            staging: false,
            film: false,
            timed: Default::default(),
        };
        let mut owners = Owners::from([("Other".into(), MAX_OWNERS)]);
        assert!(ast
            .children(frame.clone(), Features::default(), build(owners.clone()))
            .is_err());
        owners.clear();
        let (code, _, batch) = ast
            .children(frame.clone(), Features::default(), build(owners.clone()))
            .unwrap();
        assert_eq!(batch.len(), 1);
        assert_eq!(code.matches("Next()").count(), 2);
        let (owner, target, _, compiled) = &batch[0];
        assert_eq!((*owner, target.as_str()), (MAX_OWNERS, "Again"));
        assert!(compiled.worker.script.contains("UMSW_Park"));
        owners.insert(target.clone(), *owner);
        let (second, _, more) = ast
            .children(frame, Features::default(), build(owners))
            .unwrap();
        assert_eq!(code, second);
        assert!(more.is_empty());
    }
    #[test]
    fn compile_and_validate_a_resumable_handler_without_a_host() {
        use super::compile::{Features, Frame, Source};
        use ums_galaxy::{effects::Effects, frames::entry::Catalog};
        let api = frontend();
        let data = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/ums_scenario/catalog/signatures.json");
        let catalog = Catalog::from_json(&std::fs::read_to_string(data).unwrap()).unwrap();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut ast = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let effects = Effects::catalog();
        let source = Source::new("trigger gt_Patrol;".into());
        let build = |owner| {
            Frame{
            name:"gt_Patrol",owner,source:&source,
            body:"unit lv_team;\n// Variable Initialization\nlv_team = GetSource();\n// Actions\nif (!runActions) { return true; }\nwhile (true) {\n Wait(RandomFixed(2.0,5.0),c_timeGame);\n UnitGetPosition(lv_team);\n}\nreturn true;",
            effects:&effects,catalog:&catalog,registry:None,readers:None,
            shapes:Default::default(),controls:Default::default(),bind:false,
            staging:true, film:false,timed:Default::default(),
        }
        };
        let first = ast
            .invocation(build(1), Features::default())
            .unwrap()
            .worker;
        assert_eq!(first.count, 1);
        assert!(first.fields.iter().any(|(name, _)| name == "lv_team"));
        // The editor initializes the local before calling the worker. On
        // resume, load the captured unit instead of repeating that effect.
        let (worker, invoke) = ums_galaxy::frames::entry::bridge(&first.script, 1).unwrap();
        assert_eq!(invoke, "uwEntry1=lv_team; UMSW_Run1();");
        assert!(!worker.contains("GetSource()"));
        assert!(worker.contains("lv_team=uwEntry1;"));
        assert!(worker.contains("lv_team=uwDataunit1[uwSlot];"));
        assert_eq!(first.script.matches("RandomFixed(").count(), 1);
        assert!(first.script.contains("UMSW_Park"));
        let next = ast
            .invocation(build(2), Features::default())
            .unwrap()
            .worker;
        assert_ne!(first.script, next.script);
        let repeat = ast
            .invocation(build(1), Features::default())
            .unwrap()
            .worker;
        assert_eq!(first.script, repeat.script);
        assert_eq!(first.fields, repeat.fields);
    }
    #[test]
    fn region_batch_ordinals_claim_all_listeners_once() {
        let api = frontend();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut reader = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let code = include_str!("../../../src/tests/fixtures/region-batch49.galaxy");
        let fields = [
            ("gv_stage.first", "bool"),
            ("gv_stage.pad", "region"),
            ("gt_Left", "trigger"),
            ("gt_Right", "trigger"),
        ]
        .map(|(key, kind)| (key.to_string(), kind.to_string(), vec![]));
        let sources = vec![String::new(), code.to_owned()];
        let mut plan = reader
            .project_regions(
                &sources,
                &[],
                &[],
                &Default::default(),
                &ums_galaxy::effects::Effects::catalog(),
                Default::default(),
            )
            .unwrap();
        plan.bind(&mut reader, &sources, &fields).unwrap();
        assert_eq!(plan.batches.batches.len(), 1);
        assert_eq!(plan.batches.batches[0].handlers.len(), 2);
        assert_eq!(
            plan.startup
                .iter()
                .filter(|(k, _)| k == "gv_stage.pad")
                .count(),
            1
        );
        assert_eq!(plan.batches.records[0].0, 1);
        assert!(plan.listeners.local.is_empty());

        let mut observe = |texts: &[String]| {
            reader
                .observe_regions(texts, &plan.batches.batches, &[], &Default::default())
                .unwrap()
        };
        let journal = observe(&sources);
        assert_eq!(journal.batches, [1]);
        assert_eq!(journal.text.len(), 1);
        assert_eq!(journal.text[0].0, 1);
        assert!(journal.text[0].1.contains("UMS.listen50.1"));
        let left = "TriggerAddEventUnitRegion(gt_Left,null,gv_stage.pad,true);";
        let right = "TriggerAddEventUnitRegion(gt_Right,null,gv_stage.pad,false);";
        let swapped = code
            .replace(left, "PLACEHOLDER")
            .replace(right, left)
            .replace("PLACEHOLDER", right);
        // Keep the original ownership plan and alter only the final worker.
        for stale in [
            vec![String::new(), swapped],
            vec![
                String::new(),
                code.replace(right, &right.replace("false", "true")),
            ],
            vec![format!("void Extra(){{{left}}}"), code.to_owned()],
            vec![String::new(), journal.text[0].1.clone()],
        ] {
            let denied = observe(&stale);
            assert!(denied.batches.is_empty());
            assert!(denied.text.is_empty());
        }
    }

    #[test]
    fn startup_ordinals_include_cross_file_initializers_and_reject_extra_writers() {
        let api = frontend();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut reader = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let code = include_str!("../../../src/tests/fixtures/region-arguments49.galaxy");
        let (includes, init) = code.split_once("void InitMap").unwrap();
        let mut sources = vec![includes.to_owned(), format!("void InitMap{init}")];
        let mut project = |texts: &[String]| {
            reader
                .project_regions(
                    texts,
                    &[],
                    &[],
                    &Default::default(),
                    &ums_galaxy::effects::Effects::catalog(),
                    Default::default(),
                )
                .unwrap()
        };
        let result = project(&sources);
        assert_eq!(
            result
                .startup
                .iter()
                .map(|r| r.0.as_str())
                .collect::<Vec<_>>(),
            ["gv_slot.first", "gv_slot.second"]
        );
        assert_eq!(result.arguments.len(), 1);
        assert_eq!(result.arguments[0].0, "gv_alias");
        assert_eq!(result.arguments[0].2, ["gv_slot.first", "gv_slot.second"]);
        sources.push("void Change(){ Hold(RegionEntireMap()); }".into());
        assert!(project(&sources).arguments.is_empty());
    }

    #[test]
    fn region_reader_requires_the_actual_signature_and_body() {
        use super::readers::Definition;
        use ums_galaxy::inventory::readers::GEOMETRY;
        let api = frontend();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut reader = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let define = |name: &str, body: &str| Definition {
            name: name.into(),
            declaration: Some(("point".into(), "region r".into(), body.into())),
        };
        for (expr, shadow, valid) in [
            ("RegionGetCenter(r)", None, true),
            ("RegionGetCenter(r,1)", None, false),
            ("RegionGetCenter(r)", Some("Leak(r);return null;"), false),
            ("RegionGetCenter(r)", Some("return Sample(r);"), false),
            (
                "RegionGetCenter(r)",
                Some("return RegionGetBoundsMax(r);"),
                true,
            ),
        ] {
            let mut input = vec![
                define("Outer", "return Sample(r);"),
                define("Sample", &format!("return {expr};")),
            ];
            if let Some(body) = shadow {
                input.push(define("RegionGetCenter", body))
            }
            let allowed = reader
                .region_readers(input, GEOMETRY.iter().map(|s| s.to_string()).collect())
                .unwrap();
            assert_eq!(allowed.contains("Sample/1/0"), valid);
            assert_eq!(allowed.contains("Outer/1/0"), valid);
            let shapes = reader
                .local_shapes(
                    (
                        "region area;",
                        "",
                        "area=RegionCircle(p,2);Use(Outer(area));",
                    ),
                    vec!["area".into()],
                    Some(allowed),
                    Default::default(),
                )
                .unwrap();
            assert_eq!(shapes.contains_key("area"), valid);
        }
    }

    #[test]
    fn projected_image_keeps_the_cursor_across_a_generated_instant_fade() {
        let api = frontend();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("project").unwrap(), false);
        let mut reader = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let builder = r#"/* 🚀 */ DialogCreate(320,60,c_anchorBottom,0,0,true);
gv_screen.panel=DialogLastCreated();
libNtve_gf_CreateDialogItemImage(DialogLastCreated(),100,20,c_anchorTopLeft,0,0,StringToText(""),"test.dds",c_triggerImageTypeNormal,true,Color(100.0,100.0,100.0),c_triggerBlendModeNormal);
UMSX_Fade(DialogControlLastCreated(),PlayerGroupAll(),0.0,50.0);
gv_screen.bg=DialogControlLastCreated();"#;
        let mut image = |body: &str| {
            reader
                .projected_controls(body)
                .unwrap()
                .registrations
                .iter()
                .any(|(path, kind, _)| path == "gv_screen.bg" && kind == "Control")
        };
        assert!(image(builder));
        assert!(image(
            &builder.replace("UMSX_Fade", "DialogControlFadeTransparency")
        ));
        for bad in [
            builder.replace("0.0,50.0", "1.0,50.0"),
            builder.replace("0.0,50.0", "0.0,Amount()"),
            builder.replace("PlayerGroupAll()", "Audience()"),
            builder.replace("UMSX_Fade", "Unknown"),
            builder.replace("UMSX_Fade(", "UMSX_Fade(other,"),
            builder.replace("gv_screen.bg=", "Interrupt();gv_screen.bg="),
        ] {
            assert!(!image(&bad), "{bad}");
        }
    }

    #[test]
    fn regional_observers_keep_authored_orders_separate() {
        use ums_galaxy::{inventory::policy::Field, transfer::listeners::ownership::Inventory};
        let api = frontend();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut reader = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let source = r#"/* 🚀 */struct Stage { bool first; region pad; };
Stage gv_stage;
trigger gt_Left;
trigger gt_Right;
bool Left(bool a,bool b){return true;}
bool Right(bool a,bool b){return true;}
void InitGlobals(){gv_stage.first=true;}
void InitMap(){
 InitGlobals();
 gt_Right=TriggerCreate("Right");
 gt_Left=TriggerCreate("Left");
}
void Start(){
    if (gv_stage.first) {
        gv_stage.pad = RegionRect(-1.0,2.0,3.0,4.0);
        TriggerAddEventUnitRegion(gt_Left,null,gv_stage.pad,true);
        TriggerAddEventUnitRegion(gt_Right,null,gv_stage.pad,false);
        gv_stage.first = false;
    }
}
"#;
        let inventory = || {
            let fields = [
                ("gv_stage.first", "bool"),
                ("gv_stage.pad", "region"),
                ("gt_Left", "trigger"),
                ("gt_Right", "trigger"),
            ]
            .into_iter()
            .map(|(name, ty)| Field {
                path: name.into(),
                kind: ty.into(),
                axes: vec![],
            })
            .collect();
            Inventory::new(fields, Default::default(), Default::default())
        };
        let build = |reader: &mut Analysis<'_>, extra: &str| {
            reader
                .region_batches(inventory(), &[extra.into(), source.into()], [1].into())
                .unwrap()
        };
        for guard in [
            "gv_stage.first == true",
            "true == gv_stage.first",
            "false != gv_stage.first",
            "!(!gv_stage.first)",
            "!(gv_stage.first == false)",
        ] {
            let form = source.replace("if (gv_stage.first)", &format!("if ({guard})"));
            let groups = reader
                .region_batches(inventory(), &[form], [0].into())
                .unwrap();
            assert_eq!(groups.batches.len(), 1, "{guard}");
        }
        for guard in [
            "!gv_stage.first",
            "gv_stage.first == false",
            "gv_stage.first && SideEffect()",
            "SideEffect() == true",
        ] {
            let form = source.replace("if (gv_stage.first)", &format!("if ({guard})"));
            let groups = reader
                .region_batches(inventory(), &[form], [0].into())
                .unwrap();
            assert!(groups.batches.is_empty(), "{guard}");
        }
        let init = "gv_stage.pad=RegionRect(8.0,9.0,10.0,11.0);";
        let setup = source.replace(
            "gv_stage.first=true;",
            &format!("gv_stage.first=true;{init}"),
        );
        for form in [
            setup.clone(),
            setup.replace(
                "RegionRect(8.0,9.0,10.0,11.0)",
                "RegionCircle(Point(1,2),3)",
            ),
        ] {
            let result = reader
                .region_batches(inventory(), &[form], [0].into())
                .unwrap();
            assert_eq!(result.batches.len(), 1);
            assert!(result.records[0]
                .3
                .contains(r#"["initial","gv_stage.pad","#));
        }
        for bad in [
            setup.replace(init, &format!("if(gv_stage.first){{{init}}}")),
            setup.replace(init, &init.repeat(2)),
            setup.replace("8.0", "Value()"),
            setup.replace(" InitGlobals();", ""),
            setup.replace(" InitGlobals();", " InitGlobals(); InitGlobals();"),
            format!("{setup} void Override(){{{init}}}"),
            format!("{setup} void Leak(){{Escape(gv_stage.pad);}}"),
        ] {
            let result = reader
                .region_batches(inventory(), std::slice::from_ref(&bad), [0].into())
                .unwrap();
            assert!(result.batches.is_empty(), "{bad}");
        }
        let result = build(&mut reader, "");
        assert_eq!(result.batches.len(), 1);
        assert_eq!(result.batches[0].handlers[0].0, "gt_Right");
        assert_eq!(result.records.len(), 1);
        assert_eq!(result.records[0].0, 1);
        assert_eq!(result.records[0].2, "Start");
        let escaped = format!("{source}\nvoid Alter(){{gv_stage.first=true;}}");
        let unsealed = reader
            .region_batches(inventory(), &[escaped], [0].into())
            .unwrap();
        assert!(unsealed.batches.is_empty());
        assert_eq!(unsealed.records.len(), 1);
        assert_eq!(result.records[0].3, unsealed.records[0].3);
        let observed = reader
            .observe_regions(
                &[String::new(), source.into()],
                &result.batches,
                &[],
                &Default::default(),
            )
            .unwrap();
        assert_eq!(observed.batches, [1]);
        let [(1, code)] = observed.text.as_slice() else {
            panic!("Only the declaring component should change")
        };
        assert!(code.find("gt_Left,null").unwrap() < code.find("gt_Right,null").unwrap());
        assert!(code.contains("UMS.listen50.1.2"));
        for other in [
            "void Other(){TriggerDestroy(gt_Left);}",
            "void RegionRect(){}",
        ] {
            assert!(build(&mut reader, other).batches.is_empty())
        }
    }

    #[test]
    fn native_positions_and_shadowed_calls() {
        let api = frontend();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut reader = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let source = "/* 🚀 */void InitMap(){TriggerDestroy(TriggerCreate(\"Run\"));}";
        let (sites, defs) = reader.trigger_sites(source).unwrap();
        assert!(defs.is_empty());
        assert_eq!(sites.len(), 2);
        for (offset, callee, _) in sites {
            assert!(source
                .chars()
                .skip(offset)
                .collect::<String>()
                .starts_with(&callee));
        }
        let (start, open, stop) = reader.entry(source).unwrap().unwrap();
        assert_eq!(source.chars().nth(start), Some('v'));
        assert_eq!(source.chars().nth(open - 1), Some('{'));
        assert_eq!(source.chars().nth(stop), Some('}'));

        let prefix = "// \u{1f7e2} \u{1f680}\n/* \u{1f601} */ ";
        let call = "TriggerAddEventTimer(\n t, gv_wave);";
        let snippet = format!("{prefix}{call} // preserved\n");
        let sites = reader.binding_sites(&snippet, true).unwrap();
        assert_eq!(sites.len(), 1);
        assert_eq!(
            (sites[0].0, sites[0].1),
            (prefix.chars().count(), prefix.chars().count() + call.len())
        );
        let clock =
            format!("void F(){{{prefix}TriggerAddEventTimePeriodic(t,1.0,c_timeGame); // note\n}}");
        let (start, end, ..) = reader
            .periodic_site(&clock, "t", "TriggerAddEventTimePeriodic")
            .unwrap()
            .unwrap();
        assert_eq!(
            clock
                .chars()
                .skip(start)
                .take(end - start)
                .collect::<String>(),
            "TriggerAddEventTimePeriodic(t,1.0,c_timeGame);"
        );
        let program = "void Local(){} void Run(){Local();}";
        assert_eq!(
            reader
                .calls(program.into(), vec!["Local".into()], true)
                .unwrap(),
            json!([])
        );
        assert_eq!(reader.statements("Wait(1.0,1);").unwrap()[0].0, 0);
    }
    #[test]
    fn ai_clock_is_installed_once_with_the_original_domain() {
        let api = frontend();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut ast = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let source = r#"trigger gt_Wake;
            bool gt_Wake_Func(bool testConds,bool runActions){return true;}
            void gt_Wake_Init(){
                gt_Wake=TriggerCreate("gt_Wake_Func");
                TriggerAddEventTimeElapsed(gt_Wake,2.0,c_timeAI);
            }
            void InitTriggers(){gt_Wake_Init();}
            void InitMap(){InitTriggers();}"#;
        let mut compile = |s: &str| {
            ast.project_clocks(s, Default::default(), Some("InitMap".into()))
                .unwrap()
        };
        for (src, install) in [
            (source.to_owned(), "UMSA_Once(gt_Wake,"),
            (
                source.replace("TimeElapsed", "TimePeriodic"),
                "UMSA_Clock(gt_Wake,",
            ),
        ] {
            let plan = compile(&src);
            assert_eq!(plan.ai_clocks["gt_Wake"], plan.keys["gt_Wake"]);
            assert_eq!(plan.output.runtime.matches(install).count(), 1);
            assert!(plan.output.runtime.contains(",2.0,c_timeAI);"));
            assert!(!plan.output.code.contains("TriggerAddEventTime"));
        }
        for src in [
            source.replace("c_timeAI", "domain"),
            format!("int c_timeAI;{source}"),
            source.replace("2.0", "Delay()"),
            source.replace("TriggerAddEvent", "if (Ready()) TriggerAddEvent"),
            source.replace("return true;", "EventTimer();return true;"),
        ] {
            assert!(compile(&src).keys.is_empty(), "{src}");
        }
    }

    #[test]
    fn countdown_visibility_before_publication_preserves_the_clock_not_the_audience() {
        use ums_galaxy::transfer::Names;
        let api = frontend();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut ast = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let empty = Names::new();
        let started = Names::from(["gv_clock".to_owned()]);
        let source = r#"
            timer gv_clock;
            int gv_panel;
            void InitGlobals(){gv_clock=TimerCreate();}
            void InitMap(){InitGlobals();}
            void Build(){
                TimerStart(gv_clock,5.0,false,c_timeGame);
                TimerWindowCreate(TimerLastStarted(),StringExternal("Title"),true,false);
                TimerWindowShow(TimerWindowLastCreated(),PlayerGroupAll(),true);
                gv_panel=TimerWindowLastCreated();
            }
            void Close(){TimerWindowDestroy(gv_panel);}"#;
        for src in [
            source.to_string(),
            source.replace("(),true);", "(),false);"),
            source.replace("TimerLastStarted()", "gv_clock"),
        ] {
            let plan = ast.timer_windows(&src, &empty, &empty).unwrap();
            assert_eq!(plan.bind(&started).unwrap().0["gv_panel"], "gv_clock");
            let body = plan.recipes["gv_panel"].as_ref().unwrap();
            assert!(!body.contains("TimerWindowShow") && !body.contains("TimerStart"));
        }
        for src in [
            source.replace("PlayerGroupAll()", "PlayerGroupSingle(Next())"),
            source.replace("(),true);", "(),Toggle());"),
            source.replace("gv_panel=Timer", "Wait(0,c_timeGame);gv_panel=Timer"),
            format!("playergroup PlayerGroupAll(){{return null;}}{source}"),
        ] {
            assert!(ast.window_templates(&src).unwrap().is_empty());
        }
    }

    #[test]
    fn countdown_layout_needs_a_started_timer_and_exclusive_window() {
        use ums_galaxy::transfer::Names;
        let api = frontend();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut ast = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let source = r#"
            timer gv_clock;
            int gv_window;
            void InitGlobals(){gv_clock=TimerCreate();}
            void InitMap(){InitGlobals();}
            void Build(){
                TimerStart(gv_clock,5.0,false,c_timeGame);
                TimerWindowCreate(TimerLastStarted(),StringExternal("Title"),true,false);
                TimerWindowSetStyle(TimerWindowLastCreated(),c_timerWindowStyleVerticalTitleTime,false);
                gv_window=TimerWindowLastCreated();
                TimerWindowSetAnchor(TimerWindowLastCreated(),c_anchorTop,0,100);
            }"#;
        let empty = Names::new();
        let plan = ast.timer_windows(source, &empty, &empty).unwrap();
        assert_eq!(plan.bind(&empty).unwrap(), Default::default());
        let started = Names::from(["gv_clock".to_owned()]);
        let (clocks, layouts) = plan.bind(&started).unwrap();
        assert_eq!(clocks["gv_window"], "gv_clock");
        assert_eq!(
            layouts["gv_window"],
            "c_timerWindowStyleVerticalTitleTime,false,c_anchorTop,0,100"
        );
        let external = Names::from(["gv_window".to_owned()]);
        let plan = ast.timer_windows(source, &external, &empty).unwrap();
        assert_eq!(plan.bind(&started).unwrap(), Default::default());
        assert!(plan.direct.is_empty());
    }
    #[test]
    fn native_vision_project_reads_original_and_publishes_one_file() {
        use sight::Project;
        let api = frontend();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut analysis = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let prefix = "/* 🚀 */\nrevealer[2] gv_signal;\n";
        let handler="bool gt_Start_Func(bool testConds,bool runActions){VisRevealerCreate(1,RegionFromId(7));gv_signal[1]=VisRevealerLastCreated();return true;}";
        let original = format!("{prefix}{handler}");
        let project = Project {
            code: original.clone(),
            original: Some(original),
            ids: vec![7],
            ..Project::default()
        };
        let (file, patch) = analysis.map_vision(project).unwrap().unwrap();
        assert_eq!(file, None);
        assert!(patch.source.starts_with(prefix));
        assert!(patch.source.contains("UMSR47_VisRevealerCreate("));
        assert_eq!(patch.program.entries[0].0, "gv_signal[i0]");
        assert_eq!(patch.program.entries[0].1, [("i0".to_string(), 2)]);
        assert!(patch.runtime.contains("void UMSR47_LoadVision()"));
        let include="include \"TriggerLibs/NativeLib\"\nvoid Run(){VisRevealerCreate(1,RegionEntireMap());}".to_owned();
        let project = Project {
            includes: vec!["void Init(){}".into(), include.clone()],
            ..Default::default()
        };
        let (file, patch) = analysis.map_vision(project).unwrap().unwrap();
        assert_eq!(file, Some(1));
        assert!(patch
            .source
            .starts_with("include \"TriggerLibs/NativeLib\""));
        assert!(patch.source.contains("UMSR47_VisRevealerCreate("));
        let two = Project {
            includes: vec![include.clone(), include],
            ..Default::default()
        };
        assert!(analysis.map_vision(two).unwrap().is_none());
    }

    #[test]
    fn storage_keeps_map_scope_and_library_scope_separate() {
        let api = frontend();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut reader = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let code="struct Item { int count; }; Item[4] gv_set; int localLibraryId; void Run(){int gv_local;}";
        let map = reader
            .declarations(code, vec![], false, true)
            .unwrap()
            .unwrap();
        assert_eq!(map[0].0, "gv_set[i0].count");
        assert!(!map.iter().any(|(p, _, _)| p == "gv_local"));
        let all = reader
            .declarations(code, vec![], true, false)
            .unwrap()
            .unwrap();
        assert!(all.iter().any(|(p, _, _)| p == "localLibraryId"));
        assert!(!all.iter().any(|(p, _, _)| p == "gv_local"));
    }

    #[test]
    fn recovery_error_is_distinct_from_a_missing_proof() {
        let cache = Cache::default();
        let mut vm = Session::new("function umsQ(){return null;}".into(), false);
        assert_eq!(
            vm.analyze(&cache, Policy::Disabled, "umsQ", &[]),
            Ok(Scalar::Null)
        );
        assert!(vm
            .analyze(&cache, Policy::Disabled, "umsMissing", &[])
            .is_err());
        assert!(!vm.active());
    }
}
