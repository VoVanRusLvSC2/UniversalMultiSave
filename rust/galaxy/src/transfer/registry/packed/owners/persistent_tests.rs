use super::*;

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
