//! Validate standalone helpers with the production grammar. The JavaScript
//! simulations intentionally translate types and cannot catch reserved names.
use std::{fs, path::Path};
use ums_recovery::{
    analysis::{compile::Validator, Analysis},
    frontend::Frontend,
    query::{Cache, Policy, Session},
};

fn worker_frontend(root: &Path) -> Frontend {
    let read = |name: &str| fs::read_to_string(root.join("catalog").join(name)).unwrap();
    Frontend::load(
        &root.join("frontend/recovery"),
        &read("sdk_types.json"),
        &read("signatures.json"),
    )
    .unwrap()
}

#[test]
fn standalone_galaxy_functions_obey_the_worker_grammar() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let frontend = worker_frontend(&root);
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
            || (!first.contains('(') && name != "WidgetGraph")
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
        // Instantiate a one-column row. The emitter supplies a statement
        // block here, and a bare placeholder parses as a declaration.
        if name == "RenewedRows130" {
            code = code.replace(
                "CASES130",
                "if (i1==0) { leader=0; kind=c_triggerControlTypeButton; }",
            );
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

#[test]
fn variant_table_expansion_rejects_reserved_identifiers() {
    use ums_galaxy::{
        inventory::widget_sites::panels::tables::Table,
        transfer::registered::{
            panels::{hosts::Inventory, Plan},
            Slot,
        },
    };

    // Validate the same expansion used in the map, including the two
    // different loops in the paired shell and the anonymous header claims.
    let table = Table {
        host: "gv_host".into(),
        alias: "gv_tabs[4]".into(),
        columns: ["gv_names", "gv_values", "gv_arrows"].map(String::from),
        headers: ["Image", "Label", "Label"].map(String::from).to_vec(),
    };
    let mut plan = Plan::default();
    let mut fields = vec![];
    for path in [&table.host, &table.alias]
        .into_iter()
        .cloned()
        .chain(table.columns.iter().map(|name| format!("{name}[i0]")))
    {
        let control = path.ends_with("[i0]");
        let kind = if control { "Control" } else { "Dialog" };
        let axes = if control {
            vec![("i0".into(), "7".into())]
        } else {
            vec![]
        };
        plan.slots.insert(
            path.clone(),
            Slot {
                kind: kind.into(),
                ..Default::default()
            },
        );
        fields.push((path, kind.into(), axes));
    }
    let inventory = Inventory {
        tables: vec![table],
        ..Default::default()
    };
    let surfaces = inventory
        .emit(&mut plan, &fields, &Default::default(), &Default::default())
        .unwrap();
    assert_eq!(surfaces.signatures.len(), 1);
    let code = surfaces.code.join("\n");
    assert!(code.contains("bool UMSP51_Table") && code.contains("bool UMSP50_Shell"));
    assert!(!code.contains('@'));

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let frontend = worker_frontend(&root);
    let cache = Cache::default();
    let mut session = Session::new(frontend.bundle("worker").unwrap(), false);
    let reader = Analysis {
        frontend: &frontend,
        worker: &mut session,
        cache: &cache,
        policy: Policy::Memory,
    };
    let validator = Validator::default();
    validator.check(&reader, &code).unwrap();
    // A type name is invalid both as a helper parameter and as a row local.
    for symbol in ["markerSeat51", "hasMarker51"] {
        let damaged = code.replace(symbol, "marker");
        assert_ne!(damaged, code);
        assert!(validator.check(&reader, &damaged).is_err(), "{symbol}");
    }
}
