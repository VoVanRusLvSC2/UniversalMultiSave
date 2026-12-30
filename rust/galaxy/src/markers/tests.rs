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
    assert!(!src.contains("@free") && !guards.contains("@free"));
    assert!(src.contains("(true && umsrTarget!=null)"));
    for template in ["MarkerSeriesIO50", "MarkerSeriesCheck50"] {
        let rendered = clocks["pin"].template(template, "pin").unwrap();
        assert!(!rendered.contains("@free"));
        assert!(rendered.contains("true &&"));
    }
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

const TIMED_ARRAY: &str = r#"
int[2] gv_flags;
void Set() {
    libNtve_gf_CreatePingFacingAngle(PlayerGroupAll(),"Signal",P(),C(),524287.0,45.0);
    PingSetUnit(PingLastCreated(),EventUnit());
    gv_flags[UnitGetOwner(EventUnit())]=PingLastCreated();
    PingSetTooltip(PingLastCreated(),StringExternal("Text"));
    libNtve_gf_CreatePingFacingAngle(PlayerGroupAll(),"Signal",P(),C(),524287.0,45.0);
    gv_flags[1]=PingLastCreated();
}
void Clear(){PingDestroy(gv_flags[1]);}
"#;

fn timed_array(
    original: &str,
    workers: &str,
    libraries: &[String],
) -> (edits::Publication, Vec<Creation>) {
    let calls = inventory(
        vec![(
            "gv_flags".into(),
            ("\"Signal\"".into(), "524287.0".into()),
            2,
        )],
        false,
    )
    .calls;
    let mut patch = edits::Publication {
        units: [
            String::new(),
            workers.replace("EventUnit()", "uwEventUnit").replace(
                "PingDestroy(gv_flags[1]);",
                "PingDestroy(gv_flags[1]); gv_flags[1]=0;",
            ),
        ],
        clocks: vec![],
    };
    arrays::track(original, libraries, &calls, &mut patch).unwrap();
    (patch, calls)
}

#[test]
fn timed_array_honors_captured_indices_and_displaced_targets() {
    let (patch, fields) = timed_array(TIMED_ARRAY, TIMED_ARRAY, &[]);
    assert_eq!(patch.clocks.len(), 2);
    let workers = &patch.units[1];
    let names = fields.iter().map(|(f, _)| f.clone()).collect::<Names>();
    let mut rows = vec![format!(
        "MarkerArray50\tPing\tgv_flags\t{}",
        arrays::receipt(workers, "gv_flags").unwrap()
    )];
    for (field, clock) in &patch.clocks {
        rows.push(format!("PersistentMarker\tPing\t{field}\tFactory"));
        rows.push(format!(
            "MarkerClock50\tPing\t{field}\t{}\t{}",
            clock.id, clock.span
        ));
        rows.push(format!(
            "MarkerSeries50\tPing\t{field}\t{}",
            clock.model.as_deref().unwrap()
        ));
    }
    let clocks = patch.clocks.into_iter().collect();
    let (mut code, paths) = emit(fields, &clocks, &names, &names).unwrap();
    code += &preflight(paths, &clocks);
    let ctx = owners::Inputs {
        original: TIMED_ARRAY,
        transformed: workers,
        workers,
        code: &code,
        clocks,
        ..Default::default()
    };
    assert!(ctx.classify(names.clone()).verified.contains("gv_flags[]"));
    assert!(code.contains("PingGetUnit(id)!=UMS_LoadUnit(k)"));
    assert!(code.contains("UMS_SaveBool(k+\"Attached\",PingGetUnit(id)!=null)"));
    let total = format!("{workers}\n{code}\nUMSX_Bind(24,TriggerCreate(\"UMSR_CheckMarkers\"));");
    let check = |src: &str| packed::verify(&crate::packed::tokens(src).unwrap(), &rows, true);
    check(&total).unwrap();
    for broken in [
        total.replace("UMSA50_Set_gv_flags(1,PingLastCreated());", ""),
        total.replace("UMSA50_Set_gv_flags(1,", "UMSA50_Set_gv_flags(0,"),
        total.replace("PingGetUnit(id)!=UMS_LoadUnit(k)", "false"),
        total.replace("PingSetDuration(id,left)", "PingSetDuration(id,0.0)"),
        total.replace("if (slot==1)", "if (slot==0)"),
    ] {
        assert!(check(&broken).is_err());
    }
}

#[test]
fn timed_array_refuses_mixed_models_unmatched_publications_and_escapes() {
    for unsafe_src in [
        TIMED_ARRAY.replace("PingSetUnit(", "Wait(1.0); PingSetUnit("),
        TIMED_ARRAY.replace("PingSetUnit(", "other[0]=PingLastCreated(); PingSetUnit("),
        TIMED_ARRAY.replacen("\"Signal\"", "\"Other\"", 1),
        TIMED_ARRAY.replace(
            "gv_flags[1]=PingLastCreated();",
            "gv_flags[Next()]=PingLastCreated();",
        ),
        format!("{TIMED_ARRAY} void Leak(){{ Alias(gv_flags[1]); }}"),
        format!("{TIMED_ARRAY} void Reset(){{ gv_flags[0]=c_invalidPingId; }}"),
        format!("{TIMED_ARRAY} void PingSetUnit(int p,unit u){{}}"),
    ] {
        assert!(timed_array(&unsafe_src, &unsafe_src, &[])
            .0
            .clocks
            .is_empty());
    }
    let missing = TIMED_ARRAY.replace("gv_flags[1]=PingLastCreated();", "");
    assert!(timed_array(TIMED_ARRAY, &missing, &[]).0.clocks.is_empty());
    assert!(
        timed_array(TIMED_ARRAY, TIMED_ARRAY, &["gv_flags[1]=0;".into()])
            .0
            .clocks
            .is_empty()
    );
}
