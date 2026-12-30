//! Validate standalone helpers with the production grammar. The JavaScript
//! simulations intentionally translate types and cannot catch reserved names.
use std::{fs, path::Path};
use ums_recovery::{
    analysis::{compile::Validator, Analysis},
    frontend::Frontend,
    query::{Cache, Policy, Session},
};

#[test]
fn standalone_galaxy_functions_obey_the_worker_grammar() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let read = |name: &str| fs::read_to_string(root.join("catalog").join(name)).unwrap();
    let frontend = Frontend::load(
        &root.join("frontend/recovery"),
        &read("sdk_types.json"),
        &read("signatures.json"),
    )
    .unwrap();
    let cache = Cache::default();
    let mut session = Session::new(frontend.bundle("worker").unwrap(), false);
    let reader = Analysis {
        frontend: &frontend,
        worker: &mut session,
        cache: &cache,
        policy: Policy::Memory,
    };
    let validator = Validator::default();
    assert!(validator
        .check(&reader, "void Bad(){ int marker; }")
        .is_err());
    let mut checked = Vec::new();
    for entry in fs::read_dir(root.join("galaxy")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|x| x != "galaxy") {
            continue;
        }
        let mut code = fs::read_to_string(&path).unwrap();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        // Placeholders and statement fragments need a concrete owner. Their
        // actual expansions go through the same validator at publication.
        let first = code
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with("//"))
            .unwrap_or_default();
        if code.contains('@')
            || !first.contains('(')
            || !matches!(
                first.split_whitespace().next(),
                Some(
                    "int"
                        | "fixed"
                        | "string"
                        | "void"
                        | "bool"
                        | "unit"
                        | "trigger"
                        | "timer"
                        | "point"
                        | "region"
                        | "actor"
                        | "text"
                        | "playergroup"
                        | "color"
                        | "unitgroup"
                )
            )
        {
            continue;
        }
        // The emitter appends per-map registrations and closes this function.
        if name == "PeriodicEvents" {
            code.push_str("\n}\n");
        }
        validator
            .check(&reader, &code)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        checked.push(name);
    }
    for required in [
        "TransparentCurve50",
        "TransparentSeed50",
        "OrderedWindow50",
        "WindowMember50",
    ] {
        assert!(checked.iter().any(|name| name == required), "{required}");
    }
    eprintln!("Validated {} Galaxy helpers", checked.len());
}
