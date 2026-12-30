use super::*;

#[test]
fn relative_surface_keeps_key_parent_and_phase_bound() {
    let rows = [
        "StartupRoot50\tDialog\tstats".into(),
        "WindowSlots50\tDialog\tstats\t-".into(),
        "StartupRelative50\tDialog\tstats\troot".into(),
        "StartupPresence50\tDialog\tstats\ttrue".into(),
        "StartupPresence50\tDialog\troot\ttrue".into(),
    ];
    let root = key("root", "Dialog");
    let id = key("stats", "Dialog");
    let src = format!(
        r#"
        {} {} {} {} {}
        void UMS_AutoSave(){{
            k={root}; if(!UMSF50_StartupPresence(k,root,true)){{return;}}
            k={id}; if(!UMSF50_StartupPresence(k,stats,true)){{return;}}
            UMS_SaveBool(k+"Live",stats>0);
            if(!UMSF50_Relative(k,stats,{root},root,0)){{return;}}
        }}
        bool UMS_AutoCheckFields(){{
            k={id}; {}
            k={root}; if(!UMSF49_FixedCell(k,root,true,true)){{return false;}}
            k={id}; if(!UMSF50_Relative(k,stats,{root},root,1)){{return false;}}
            return true;
        }}
        void UMS_AutoRestore(){{
            k={root}; if(!UMSF49_VerifyWindow(k,root)||!UMSF49_FixedCell(k,root,true,false)){{return;}}
            k={id}; if(!UMSF49_VerifyWindow(k,stats)||!UMSF50_Relative(k,stats,{root},root,2)){{return;}}
        }}
    "#,
        galaxy!("WindowGraph49"),
        galaxy!("FixedWindow49"),
        galaxy!("FixedCell49"),
        galaxy!("StartupPresence50"),
        galaxy!("StartupRelative50"),
        galaxy!("WindowSlot50")
    );
    let verify = |body: &str| {
        startup::verify(
            &lex(body).unwrap(),
            &rows,
            Names::from(["stats".to_owned()]),
            true,
        )
    };
    verify(&src).unwrap();
    // Active aliases and ordinary graph-owned windows share the fixed cell
    // helper. Their guards must remain disjoint, including the readback pass.
    let mut mixed = rows.to_vec();
    mixed.push("ActiveGroup51\tDialog\thost[i0]\thost\tclose\t17\t".into());
    let lead = format!("UMSF51_Lead{}", binding_key("host[i0]", "Dialog"));
    let helper = galaxy!("ActiveChild51");
    let additional = format!(
        r#"{src}
        {helper}
        bool ActiveCheck(){{
            if (i0=={lead}()) {{ if (!UMSF49_FixedCell(k,host[i0],true,true)) {{ return false; }} }}
            return true;
        }}
        bool ActiveAfter(){{
            if (i0=={lead}()) {{ if (!UMSF49_FixedCell(k,host[i0],true,false)) {{ return false; }} }}
            return true;
        }}
        void ActiveRestore(){{
            if (i0=={lead}()) {{ if (!UMSF51_CheckActiveWindow(k,host[i0])) {{ return; }} }}
        }}"#
    );
    let check_mixed = |body: &str| {
        startup::verify(
            &lex(body).unwrap(),
            &mixed,
            Names::from(["stats".to_owned()]),
            true,
        )
    };
    check_mixed(&additional).unwrap();
    assert!(check_mixed(&additional.replace("host[i0],true,false", "host[i0],true,true")).is_err());
    assert!(check_mixed(&additional.replace("k,host[i0]", "k,other[i0]")).is_err());
    assert!(check_mixed(&additional.replace("UMSF49_VerifyWindow(key,id) &&", "")).is_err());
    assert!(check_mixed(&(additional + " UMSF49_FixedCell(k,host[i0],true,true);")).is_err());
    for bad in [
        src.replace(",root,0)", ",other,0)"),
        src.replace(&format!(",{root},root,1)"), &format!(",{id},root,1)")),
        src.replace(",root,2)", ",root,1)"),
        src.replace("DialogGetRelativeAnchor(id)", "DialogGetAnchor(id)"),
        src.replace("DialogGetRelativeDialog(id)==parent", "true"),
    ] {
        assert!(verify(&bad).is_err());
    }
}

#[test]
fn projected_relation_must_end_in_a_covered_scalar_parent() {
    let rows = [
        "Supported\tDialog\tstats\tPersistent startup dialog, checked occupancy and surface"
            .to_string(),
        "Supported\tDialog\troot\tPersistent startup dialog, checked occupancy and surface".into(),
        "StartupPresence50\tDialog\tstats\ttrue".into(),
        "StartupPresence50\tDialog\troot\ttrue".into(),
        "StartupRoot50\tDialog\tstats".into(),
        "WindowRoot49\tDialog\tstats\t1".into(),
        "WindowEdge49\tControl\ticon\tstats\tstats".into(),
        "LiveOwnerCheck\tControl\ticon\tstats".into(),
        "LiveControl48\tControl\ticon\tstats\tc_triggerControlTypeImage".into(),
        "StartupRelative50\tDialog\tstats\troot".into(),
    ];
    let parse = |rows: &[String]| Inventory::parse(rows, &Names::new(), &Names::new());
    parse(&rows).unwrap();
    for (index, replacement) in [
        (2, "StartupPresence50\tDialog\tstats\tfalse"),
        (3, "StartupPresence50\tDialog\troot\tfalse"),
        (9, "StartupRelative50\tDialog\tstats\tstats"),
        (9, "StartupRelative50\tDialog\tstats\tother"),
        (9, "StartupRelative50\tDialog\troot\tstats"),
    ] {
        let mut broken = rows.clone();
        broken[index] = replacement.into();
        assert!(parse(&broken).is_err());
    }
}

#[test]
fn projected_lifetime_needs_both_graph_and_occupancy() {
    let rows = [
        "Supported\tDialog\tmenu\tPersistent startup dialog, checked occupancy and surface"
            .to_owned(),
        "StartupPresence50\tDialog\tmenu\ttrue".into(),
        "StartupRoot50\tDialog\tmenu".into(),
        "WindowRoot49\tDialog\tmenu\t1".into(),
        "WindowEdge49\tControl\ticon\tmenu\tmenu".into(),
        "LiveOwnerCheck\tControl\ticon\tmenu".into(),
        "LiveControl48\tControl\ticon\tmenu\tc_triggerControlTypeImage".into(),
    ];
    let parse = |rows: &[String]| Inventory::parse(rows, &Names::new(), &Names::new());
    parse(&rows).unwrap();
    for missing in 0..rows.len() {
        let mut incomplete = rows.to_vec();
        incomplete.remove(missing);
        assert!(parse(&incomplete).is_err(), "Missing evidence at {missing}");
    }
    let mut duplicated = rows.to_vec();
    duplicated.push(rows[2].clone());
    assert!(parse(&duplicated).is_err());
    let mut wrong = rows.to_vec();
    wrong[2] = "StartupRoot50\tDialog\tother".into();
    assert!(parse(&wrong).is_err());
}

// A startup dialog survives across checkpoints. A matching readback in a
// different phase or under the next field's key is not evidence for it.
#[test]
fn occupancy_must_agree_at_capture_preflight_and_readback() {
    let path = "pages[i0]";
    let id = key(path, "Dialog");
    let mask = "((i0==1))";
    let rows=[
        format!("Supported\tDialog\t{path}\tPersistent startup dialog, checked occupancy and surface (lines 21)"),
        format!("StartupPresence50\tDialog\t{path}\t{mask}"),
    ];
    let op = format!("k={id}+\"_\"+IntToString(i0);");
    let src = format!(
        r#"
        {} {} {} {}
        void UMS_AutoSave(){{
            {op} if(!UMSF50_StartupPresence(k,{path},{mask})){{return;}}
        }}
        bool UMS_AutoCheckFields(){{
            {op} if(!UMSF49_FixedCell(k,{path},{mask},true)){{return false;}} return true;
        }}
        void UMS_AutoRestore(){{
            {op} if(!UMSF49_VerifyWindow(k,{path})||!UMSF49_FixedCell(k,{path},{mask},false)){{return;}}
        }}
    "#,
        galaxy!("WindowGraph49"),
        galaxy!("FixedWindow49"),
        galaxy!("FixedCell49"),
        galaxy!("StartupPresence50")
    );
    let verify = |script: &str, rows: &[String]| verify_graph(&lex(script).unwrap(), rows, true);
    verify(&src, &rows).unwrap();
    for changed in [
        src.replacen(&op, "k=\"A_other\";", 1),
        src.replacen(mask, "true", 1),
        src.replace(&format!("{mask},true"), "false,true"),
        src.replace("VerifyWindow(k,pages[i0])", "VerifyWindow(k,pages[i1])"),
        src.replace("||!UMSF49_FixedCell", "&&!UMSF49_FixedCell"),
        src.replace("==occupied", "!=occupied"),
    ] {
        assert!(verify(&changed, &rows).is_err());
    }
    assert!(verify(&src, &rows[..1]).is_err());
    assert!(verify(&src, &rows[1..]).is_err());
}
