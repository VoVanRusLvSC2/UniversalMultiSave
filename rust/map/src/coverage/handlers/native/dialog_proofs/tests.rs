use super::*;
use serde_json::json;
use ums_galaxy::transfer::Plan;

#[test]
fn history_rejects_missing_or_ambiguous_publications_for_whole_roster() {
    let mut tree = json!({"errors":[],"calls":[[5,24,0,"DialogLastCreated",0],[30,49,0,"DialogLastCreated",0]],
            "widgets":{"dialogPublications":[["a",5],["b",30]]}});
    let names = ["a".into(), "b".into()];
    for family in [true, false] {
        let edits = publication_edits(&tree, &names, family, &Names::new())
            .unwrap()
            .unwrap();
        assert_eq!(edits.len(), 2);
        assert_eq!(edits[&5].1.starts_with("UMSF50_Publish"), family);
    }
    for rows in [
        json!([["a", 5]]),
        json!([["a", 5], ["a", 5], ["b", 30]]),
        json!([["a", 5], ["b", 5]]),
    ] {
        tree["widgets"]["dialogPublications"] = rows;
        for family in [true, false] {
            assert!(publication_edits(&tree, &names, family, &Names::new())
                .unwrap()
                .is_none());
        }
    }
}

#[test]
fn repeated_constructor_requires_two_distinct_offsets() {
    let mut tree = json!({"errors":[],"calls":[[5,24,0,"DialogLastCreated",0],[30,49,0,"DialogLastCreated",0]],
            "widgets":{"dialogPublications":[["p.win",5],["p.win",30]]}});
    let sites = Names::from(["p.win".into()]);
    let run = |t: &Value| publication_edits(t, &["p.win".into()], true, &sites).unwrap();
    let edits = run(&tree).unwrap();
    assert_eq!(edits.len(), 2);
    assert_eq!(edits[&5].1, edits[&30].1);
    for rows in [
        json!([["p.win", 5]]),
        json!([["p.win", 5], ["p.win", 5]]),
        json!([["p.win", 5], ["p.win", 30], ["p.win", 30]]),
    ] {
        tree["widgets"]["dialogPublications"] = rows;
        assert!(run(&tree).is_none());
    }
}

#[test]
fn pending_child_order_is_checked_before_private_replay() {
    let window = private_window(vec!["first".into(), "last".into()]);
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let emit = |phase| {
        window
            .emit(&plan, &plan.row("panel", "Dialog", vec![], phase).unwrap())
            .unwrap()
    };
    let save = emit(Phase::Save);
    assert!(save.code.contains("Life"));
    let checks = save.checks.join("\n");
    assert_eq!(checks.matches("UMSF49_PrivateRecord(").count(), 2);
    assert!(checks.contains(&format!(
        r#"UMSF49_PrivateOrder("{}","{}")"#,
        binding_key("first", "Control"),
        binding_key("last", "Control")
    )));
    assert!(emit(Phase::Prepare).code.contains("UMSX_Retire"));
    assert!(emit(Phase::Restore).code.contains("UMSF49_PrivateWindow"));
}

#[test]
fn journal_keeps_the_owner_guard_and_rechecks_after_prepare() {
    let mut proof = Dialogs::default();
    proof.lists.insert("list".into(), "CheckList(".into());
    let row = Plan::default()
        .row("list", "Control", vec![], Phase::Save)
        .unwrap();
    let saved = proof
        .child(
            &row,
            Output {
                code: "CheckOwner();".into(),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(saved.code.contains("CheckList(0)"));
    assert!(saved.code.contains("CheckOwner();"));
    assert!(saved.checks[0].contains("CheckList(1)"));
    assert!(saved.readback[0].contains("CheckList(2)"));
}

#[test]
fn stale_verdict_does_not_publish_any_modules_or_edits() {
    let proof = Dialogs {
        edits: vec![
            ("first".into(), "changed".into()),
            ("absent".into(), "new".into()),
        ],
        modules: vec!["helper".into()],
        ..Default::default()
    };
    let mut report = vec!["first".into()];
    let mut lines = vec![];
    assert!(proof
        .install(
            &mut Setup::default(),
            &Default::default(),
            &mut lines,
            &mut vec![],
            &mut report
        )
        .is_err());
    assert_eq!(report, ["first"]);
    assert!(lines.is_empty());
}

#[test]
fn restored_window_requires_all_three_linked_transfers_and_the_preflight() {
    use ums_galaxy::transfer::{closing::Closing, pipeline::Field, router::Router};
    let mut dialogs = Dialogs::default();
    dialogs
        .windows
        .insert("menu".into(), private_window(vec!["button".into()]));
    let mut router = Router::default();
    dialogs.configure(&mut router);
    let schedule = Schedule {
        fields: vec![Field {
            path: "menu".into(),
            kind: "Dialog".into(),
            axes: vec![],
        }],
        common: vec![0],
        prepare: vec![0],
        bounds: Default::default(),
        branches: Default::default(),
        live: Names::new(),
        images: Names::new(),
    };
    let pipeline = Pipeline {
        schedule: &schedule,
        setup: &Setup::default(),
        plan: &Plan {
            expanded: true,
            ..Default::default()
        },
        router: &router,
        closing: &Closing {
            labels: Routes::from([("k".into(), "umsLocal_k".into())]),
            ..Default::default()
        },
    };
    let mut body = pipeline
        .compile(vec![], vec![], vec![], |site, _| {
            dialogs
                .get(&site.row.path)
                .unwrap()
                .emit(pipeline.plan, site.row)
        })
        .unwrap();
    dialogs.verify(&pipeline, &body).unwrap();
    for marker in [
        "UMS_SaveBool(umsLocal_k",
        "UMSX_Retire",
        "UMSF49_PrivateWindow",
    ] {
        let i = body
            .lines
            .iter()
            .position(|line| line.contains(marker))
            .unwrap();
        let original = std::mem::take(&mut body.lines[i]);
        assert!(dialogs.verify(&pipeline, &body).is_err());
        body.lines[i] = original;
    }
    body.checks.clear();
    assert!(dialogs.verify(&pipeline, &body).is_err());
}

#[test]
fn history_and_startup_claims_cannot_own_the_same_window() {
    let source = json!({"conditional":{"panel":["Callback","startup",["label"]]},
                      "retained":{"panel":["Callback",1,["label"]]}});
    assert!(candidates(&source).is_err());
}

#[test]
fn constructor_digest_uses_only_the_guarded_body_for_the_declared_panel() {
    let key = binding_key("menu", "Dialog");
    let source = json!({"helpers":[["menu","Dialog",format!("// Header\nvoid UMSX_UI{key}() {{ Create(); }}")]]});
    assert_eq!(
        constructor(&source, "menu").unwrap(),
        ["Create", "(", ")", ";"]
    );
    let wrong = json!({"helpers":[["menu","Dialog","void Unexpected() { Create(); }"]]});
    assert!(constructor(&wrong, "menu").is_err());
}
