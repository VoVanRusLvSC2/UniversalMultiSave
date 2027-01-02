//! Execute the emitted field codec and revealer registry together. Only
//! compiler-owned templates and synthetic declarations enter this fixture.
use rquickjs::{CatchResultExt, Context, Runtime};
use ums_galaxy::{
    inventory::{
        region_keys::Keys,
        regions::{rectangle, Role},
    },
    keys::binding_key,
    transfer::region_helpers,
    vision::{Mixed, Registry},
};

fn fixture() -> String {
    let field = "gate";
    let id = 81;
    let placed = vec![id];
    let registry = Registry::new(placed.clone(), vec![], None, Default::default()).unwrap();
    let mixed = Mixed::from([(
        "known".into(),
        (placed.clone(), vec!["VisRevealerCreate/2/1".into()]),
    )]);
    let mut observer = registry
        .generate(&Default::default(), &Default::default(), &[], &mixed)
        .unwrap()
        .unwrap();
    assert!(region_helpers::vision::bind(&mut observer.header, field));
    ums_galaxy::vision::rectangles::attach(&mut observer.state, &[field, "known"].into()).unwrap();
    let plan = rectangle(
        field,
        &[id.to_string()],
        &["VisRevealerCreate/2/1".into(), "UnlistedOrigin".into()],
    );
    assert!(plan.notes[0].starts_with("Partial\tregion\t"));
    let Role::Mixed(recipe) = plan.role else {
        panic!("missing witnessed field codec");
    };
    let helpers =
        region_helpers::emit([(field.into(), recipe)].into(), 0, [field.into()].into()).unwrap();
    let source = [
        observer.header,
        observer.state,
        Keys::new(placed, vec![]).unwrap().fields(),
        helpers.join("\n"),
        region_helpers::vision::definition(field),
    ]
    .join("\n");
    include_str!("region_vision.js")
        .replace("/* EMITTED */", &javascript(&source))
        .replace("PLACED_ID", &id.to_string())
        .replace("_FIELD_KEY", &binding_key(field, "region"))
}

// Keep all expressions and function bodies intact. Translate declarations
// and the zero-initialized primitive and handle arrays from these templates.
fn javascript(source: &str) -> String {
    let mut body = String::new();
    for line in source.lines() {
        let mut code = line.to_owned();
        if let Some((ty, decl)) = line.split_once(' ') {
            let (kind, size) = ty
                .split_once('[')
                .map_or((ty, None), |(kind, n)| (kind, n.strip_suffix(']')));
            let initial = match kind {
                "int" => Some("0"),
                "bool" => Some("false"),
                "string" => Some("\"\""),
                "region" | "revealer" | "point" => Some("null"),
                _ => None,
            };
            if decl.contains('(') && (initial.is_some() || kind == "void") {
                if decl.ends_with(';') {
                    continue; // forward declaration
                }
                let (name, args) = decl.split_once('(').unwrap();
                let (args, tail) = args.split_once(')').unwrap();
                let names = args
                    .split(',')
                    .filter_map(|arg| arg.split_whitespace().last())
                    .collect::<Vec<_>>()
                    .join(",");
                code = format!("function {name}({names}){tail}");
            } else if let Some(value) = initial {
                let name = decl.strip_suffix(';').unwrap();
                code = match size {
                    Some(n) => format!("let {name}=Array({n}).fill({value});"),
                    None => format!("let {name}={value};"),
                };
            }
        }
        if let Some(ty) = code.split_whitespace().next() {
            if matches!(
                ty,
                "int" | "bool" | "fixed" | "region" | "revealer" | "string" | "point"
            ) {
                code = code.replacen(ty, "let", 1);
            }
        }
        body.push_str(&code);
        body.push('\n');
    }
    body
}

#[test]
fn witnessed_rectangle_survives_cache_eviction_and_rollback() {
    let engine = Runtime::new().unwrap();
    let context = Context::full(&engine).unwrap();
    context.with(|ctx| ctx.eval::<(), _>(fixture()).catch(&ctx).unwrap());
}

#[test]
fn camera_stage_respects_the_last_observed_action_per_seat() {
    use ums_galaxy::presentation::gui;
    let (constant, observed) = gui::replay_variants(
        vec![],
        vec![
            (
                "world".into(),
                "CameraSetBounds(PlayerGroupAll(),RegionEntireMap(),true);".into(),
            ),
            (
                "solo".into(),
                "CameraSetBounds(PlayerGroupSingle(2),RegionEntireMap(),false);".into(),
            ),
            (
                "mask".into(),
                "TerrainShowRegion(RegionEntireMap(),false);".into(),
            ),
        ],
    );
    for (use_observer, replay) in [(true, observed.unwrap()), (false, constant)] {
        let template = [
            include_str!("../../../src/ums_scenario/galaxy/CameraBounds49.galaxy"),
            include_str!("../../../src/ums_scenario/galaxy/CameraCheckpoint49.galaxy"),
            &replay,
        ]
        .join("\n");
        let body = include_str!("region_camera.js")
            .replace("/* EMITTED */", &javascript(&template))
            .replace("USE_OBSERVER", &use_observer.to_string());
        let engine = Runtime::new().unwrap();
        let context = Context::full(&engine).unwrap();
        context.with(|ctx| ctx.eval::<(), _>(body).catch(&ctx).unwrap());
    }
}
