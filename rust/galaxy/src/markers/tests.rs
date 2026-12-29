use super::*;
#[test]
fn campaign_fallback_keeps_the_direct_factory_and_storage_order() {
    let calls = merge(
        vec![("a".into(), "direct".into())],
        vec![("a".into(), "x".into()), ("b".into(), "y".into())],
        vec![("c".into(), "array".into())],
    );
    assert_eq!(calls[0].1, "direct");
    assert_eq!(calls[1].0, "b");
    assert!(calls[1].1.contains("PingCreate(PlayerGroupAll(),y"));
    assert_eq!(calls[2].0, "c");
}
#[test]
fn history_requires_a_verified_expiry() {
    let calls = vec![("pin".into(), "make".into())];
    let clocks = Clocks::from([(
        "pin".into(),
        Clock {
            id: 1,
            span: "5.0".into(),
            model: Some("\"alert\"".into()),
        },
    )]);
    assert!(emit(calls.clone(), &clocks, &Names::new(), &Names::new()).is_err());
    let names = Names::from(["pin".into()]);
    let (src, fields) = emit(calls, &clocks, &names, &names).unwrap();
    let stamp = key("pin");
    let guards = preflight(fields, &clocks);
    assert!(guards.contains(&format!("UMSM50_Valid{stamp}()")));
    for mode in ["true", "false"] {
        assert!(src.contains(&format!("UMSM50_History{stamp}({mode})")));
    }
    assert!(src.contains("Timed marker mismatch"));
}
#[test]
fn sparse_owners_require_every_dynamic_slot() {
    let ctx = owners::Inputs {
        original: "int[2] gv_pin; void W(){ PingDestroy(gv_pin[EventPlayer()]); }",
        transformed: "UMSR47_Drop_gv_pin(uwEventPlayer);",
        repaint: "",
        code: "",
        workers: "",
        excluded: Names::new(),
        clocks: Clocks::new(),
    };
    let mut slots = Names::from(["gv_pin[0]".into()]);
    assert!(ctx.classify(slots.clone()).owners.is_empty());
    slots.insert("gv_pin[1]".into());
    let evidence = ctx.classify(slots);
    assert!(evidence.owners.contains_key("gv_pin[]"));
    assert!(evidence.verified.is_empty());
}
#[test]
fn release_uses_one_nested_cursor_after_unicode_trivia() {
    let source = "// 💎\nPingDestroy(gv_a[Get(i[j])]);";
    let at = |token: &str| source.split(token).next().unwrap().encode_utf16().count();
    let start = at("PingDestroy");
    let left = at("Get");
    let right = left + "Get(i[j])".len();
    let row = (start, right + 2, "gv_a".to_string(), left, right);
    let arrays = Names::from(["gv_a".into()]);
    let output = edits::release(source, source, &arrays, vec![row.clone()]).unwrap();
    assert_eq!(output.matches("Get(i[j])").count(), 1);
    assert!(output.ends_with("UMSR47_Drop_gv_a(Get(i[j]));"));
    assert!(edits::release(source, source, &arrays, vec![row.clone(), row]).is_err());
}

#[test]
fn nested_indices_cannot_hide_a_missing_release_or_borrow_another_helper() {
    let mut ctx = owners::Inputs {
        original: "int[1] pin; void W(){ PingDestroy(pin[ids[EventPlayer()]]); }",
        transformed: "otherUMSR47_Drop_pin(ids[uwEventPlayer]);",
        repaint: "",
        code: "",
        workers: "",
        excluded: Names::new(),
        clocks: Clocks::new(),
    };
    let slots = Names::from(["pin[0]".into()]);
    assert!(ctx.classify(slots.clone()).owners.is_empty());
    ctx.transformed = "UMSR47_Drop_pin ( ids [ uwEventPlayer ] );";
    assert!(ctx.classify(slots.clone()).owners.contains_key("pin[]"));
    ctx.original = "int[1] pin; void W(){ PingDestroy(pin[MyEventPlayer()]); }";
    ctx.transformed = "UMSR47_Drop_pin(MyuwEventPlayer);";
    assert!(ctx.classify(slots).owners.is_empty());
}
