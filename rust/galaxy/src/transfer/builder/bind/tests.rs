use super::*;

fn child() -> Source {
    let mut source = Source::default();
    source.evidence.children.insert("x".into(), "win".into());
    source.evidence.kinds.insert(
        "x".into(),
        Names::from(["c_triggerControlTypeButton".into()]),
    );
    source.sites.effects.push((
        "x".into(),
        Effects {
            makers: vec![staged::BUTTON.into()],
            ..Effects::default()
        },
    ));
    source
}

#[test]
fn summary_conflicts_cannot_be_filled_from_a_staged_worker() {
    let rows = ["Partial\tControl\tx\tRecreate under win".to_owned()];
    let out = child().compile(&Registry::default(), &rows).unwrap();
    assert_eq!(out.built["x"].1, "win");
    assert_eq!(out.built["x"].2, "Child");
    assert!(out.edits[0].1.starts_with("Supported\tControl\tx\t"));
    let mut source = child();
    source.evidence.kinds.clear();
    let ops = source.sites.effects[0].1.clone();
    source.sites.effects.push(("x".into(), ops.clone()));
    source
        .stages
        .push(("fn".into(), "win".into(), "x".into(), ops));
    source
        .edges
        .push(("x".into(), "0".into(), "t".into(), "1".into()));
    source.triggers.insert("t".into(), "fn".into());
    let out = source.compile(&Registry::default(), &rows).unwrap();
    assert!(out.built.is_empty() && out.records.is_empty() && out.edits.is_empty());
}

#[test]
fn both_parent_routes_must_agree_before_proving_an_array() {
    let mut rows = [
        "ProjectedChild48\tControl\tx[i]\tleft",
        "SplitChild48\tControl\tx[i]\tright",
        "CursorGuard49\tControl\tx[i]",
    ]
    .map(String::from);
    assert!(Scope::from_rows(&rows).is_err());
    rows[1] = "SplitChild48\tControl\tx[i]\tleft".into();
    let scope = Scope::from_rows(&rows).unwrap();
    let raw = Routes::from([("x[i]".into(), "button".into())]);
    assert_eq!(
        scope.cursor_guards(&raw).unwrap(),
        Names::from(["x[]".into()])
    );
}

#[test]
fn ambiguous_grid_edges_and_cycles_are_never_trusted() {
    let mut evidence = Evidence::default();
    let mut fields = HashMap::new();
    for p in ["a[i]", "b[i]", "c[i]"] {
        evidence.projected.insert(p.into(), "d".into());
        evidence
            .raw
            .insert(p.into(), "c_triggerControlTypeButton".into());
        fields.insert(p.into(), vec![("0".into(), "5".into())]);
    }
    let ab = ("a[]".to_string(), "b[]".to_string());
    assert_eq!(
        grid_anchors(&evidence, &fields, std::slice::from_ref(&ab))["a[i]"],
        "b[i]"
    );
    for extra in [("a[]", "c[]"), ("b[]", "a[]")] {
        assert!(grid_anchors(
            &evidence,
            &fields,
            &[ab.clone(), (extra.0.into(), extra.1.into())]
        )
        .is_empty());
    }
}

#[test]
fn a_unique_frame_cannot_choose_between_two_creation_sites() {
    let mut source = child();
    let (_, ops) = source.sites.effects.pop().unwrap();
    source.evidence.kinds.clear();
    source
        .stages
        .push(("func".into(), "win".into(), "x".into(), ops.clone()));
    source.triggers.insert("trigger".into(), "func".into());
    let edge = ("x".into(), "40".into(), "trigger".into(), "7".into());
    source.edges.push(edge.clone());
    source.stages.push(source.stages[0].clone());
    assert!(source
        .join(&Registry::default(), &[])
        .unwrap()
        .staged
        .is_empty());
    source.stages.pop();
    source.edges.push(edge);
    assert_eq!(
        source.join(&Registry::default(), &[]).unwrap().staged["x"].3,
        "7"
    );
}

#[test]
fn absolute_defaults_require_a_closed_stock_constructor() {
    let report = ["Partial\tControl\tx\tRecreate under win".to_owned()];
    let compile = |s: Source| {
        s.compile(&Registry::default(), &report)
            .unwrap()
            .absolute
            .contains("x")
    };
    assert!(compile(child()));
    let mut visible = child();
    visible.sites.effects[0]
        .1
        .writes
        .push("DialogControlSetVisible".into());
    assert!(compile(visible));
    for name in [
        "DialogControlSetPositionRelative",
        "DialogControlSetFullDialog",
        "Unknown",
    ] {
        let mut s = child();
        s.sites.effects[0].1.writes.push(name.into());
        assert!(!compile(s), "{name}");
    }
    let mut leaked = child();
    leaked.sites.effects[0].1.escapes.push("Other".into());
    assert!(!compile(leaked));
    let mut mixed = child();
    mixed.sites.effects[0].1.makers.push(staged::IMAGE.into());
    assert!(!compile(mixed));
}
