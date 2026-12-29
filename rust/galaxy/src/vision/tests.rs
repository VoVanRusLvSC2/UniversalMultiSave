use super::{codec::*, hooks, proofs::*, *};
use serde_json::json;

fn field(path: &str, width: usize) -> Field {
    Field {
        path: path.into(),
        kind: "revealer".into(),
        axes: vec![("i0".into(), width.to_string())],
    }
}

#[test]
fn same_coordinates_across_all_stages() {
    let rows = vec![(
        "x[i0][i1]".into(),
        vec![("i0".into(), 3), ("i1".into(), 4)],
        2,
    )];
    let rules = Recipes::from([("x[i0][i1]".into(), Rule::Placed(vec![4, 7]))]);
    let c = Codec::build(&rows, &rules).unwrap();
    assert!(c.validate.contains("count>12"));
    assert!(c.validate.contains("position<=previous"));
    assert!(c.validate.contains("position=position*4+i1;"));
    for stage in [&c.capture, &c.validate, &c.readback] {
        assert!(stage.contains("!=4 &&") && stage.contains("!=7)"));
    }
    for stage in [&c.capture, &c.release, &c.load] {
        assert!(stage.contains("umsr50Retired0[((0*3+i0)*4+i1)]"));
    }
    assert!(c.load.find("x[i0][i1]=null;").unwrap() < c.load.find("while (n<count)").unwrap());
    assert!(c.release.contains("revealer[12]"));
    assert!(capacity(&vec![("i".into(), usize::MAX), ("j".into(), 2)]).is_none());
}

#[test]
fn empty_and_whole_do_not_retain_future_handles() {
    let entries = vec![("zero".into(), vec![], 0), ("all".into(), vec![], 1)];
    let rules = Recipes::from([("zero".into(), Rule::Empty), ("all".into(), Rule::Entire)]);
    let c = Codec::build(&entries, &rules).unwrap();
    assert!(c.capture.contains("UMS_SaveInt(\"SightRef0_\",0)"));
    assert!(c.load.contains("zero=null;"));
    assert!(c.readback.contains("umsr47Area[slot]==null"));
    assert!(!c.readback.contains("UMSR47_Placed(recipe)"));
    assert!(c.release.is_empty());
    assert!(Rule::from_codes(vec![1, 4]).is_err());
    assert!(Rule::from_codes(vec![4, 4]).is_err());
}

#[test]
fn closed_fields_do_not_borrow_ambiguous_origins() {
    let c = Candidates::new(&[field("a[i0]", 250), field("skip[i0]", 7), field("b[i0]", 6)]);
    assert_eq!(c.keys, ["a[]", "b[]"]);
    assert_eq!(
        c.placed(
            &[7, 13],
            &[json!(["a[]", [13, 7, 13]]), json!(["b[]", [9]])]
        ),
        [("a[i0]".to_string(), 3, Rule::Placed(vec![4, 5]))]
    );
    let a = c.trace(&[json!([
        "a[]",
        ["entire"],
        [["create", "clear"], ["enable"]]
    ])]);
    let b = c.trace(&[json!([
        "a[]",
        ["entire"],
        [["enable"], ["clear", "create"]]
    ])]);
    assert!(matching(a, &b).is_empty());
}

#[test]
fn replacements_use_scalar_offsets_and_reject_duplicate_sites() {
    let src = "\u{1f4a1} RegionRect()";
    let call = (2, 14, "RegionRect".into());
    let observe = |calls| hooks::observe(src, calls, &Default::default(), vec![]);
    assert_eq!(
        observe(vec![call.clone()]).unwrap(),
        "\u{1f4a1} UMSR47_RegionRect()"
    );
    assert!(observe(vec![call.clone(), call]).is_none());
}

#[test]
fn scoped_plan_preserves_lifecycle_order_and_collisions() {
    let registry = Registry::new(
        vec![7],
        vec![field("f[i0]", 4)],
        None,
        HashMap::from([("f".into(), 7)]),
    )
    .unwrap();
    let mut ctx = Context {
        timed: true,
        playable: true,
        table: true,
        ..Default::default()
    };
    let run = |ctx: &Context| {
        registry
            .generate(ctx, &HashMap::new(), &[], &Mixed::new())
            .unwrap()
    };
    let p = run(&ctx).unwrap();
    assert_eq!(
        p.capture,
        [
            "UMSR47_ExternalVision();",
            "UMSR47_SaveVision();",
            "UMSR50_SaveDurations();",
            "UMSR47_SaveTableSight();"
        ]
    );
    assert_eq!(
        p.restore,
        [
            "UMSR47_ExternalVision();",
            "UMSR47_LoadVision();",
            "UMSR47_LoadTableSight();"
        ]
    );
    assert!(p.state.contains("UMSR50_CheckDurations(total)"));
    assert!(p.header.contains("UMSR47_Adopt(f[p],p,RegionFromId(7))"));
    ctx.namespace = "void UMSR47_VisRevealerEnable()";
    assert!(run(&ctx).is_none());
}
