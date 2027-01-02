use super::super::codec::describe;
use super::*;

fn example(timed: bool, table: bool) -> (String, Vec<String>) {
    let ctx = Context {
        timed,
        table,
        ..Default::default()
    };
    let entries = vec![(
        "rec[i0].emit[i1]".to_string(),
        vec![("i0".into(), 2), ("i1".into(), 4)],
        1,
    )];
    let recipes = Recipes::new();
    let mut report = describe(&entries, &recipes);
    report.extend(
        [
            "VisionCursor50\tentry",
            "VisionPreflight50\tentry",
            "Supported\trevealer\trec[i0].emit[i1]\tNamed region source.",
        ]
        .map(String::from),
    );
    let mut capture = "UMSR47_SaveVision();".to_string();
    let mut apply = "UMSR47_LoadVision();".to_string();
    if timed {
        report.push("VisionDuration50\trevealer".into());
        capture.push_str("UMSR50_SaveDurations();");
    }
    if table {
        report.push("VisionTable\trevealer".into());
        capture.push_str("UMSR47_SaveTableSight();");
        apply.push_str("UMSR47_LoadTableSight();");
    }
    let gate = crate::templates::sections(galaxy!("TransferPhases"))["checkVision"];
    let program = ctx.state(&entries, Codec::build(&entries, &recipes).unwrap());
    (format!("{program}\nbool UMS_AutoCheckFields(){{{gate} return true;}}\nvoid UMS_AutoCapture(){{{capture}}}\nvoid UMS_AutoApply(){{{apply}}}"),report)
}

#[test]
fn provider_seats_require_verified_adoption_and_remapping() {
    use crate::{inventory::policy::Field, vision::Registry};
    let fields = vec![Field {
        kind: "revealer".into(),
        path: "eyes[i0]".into(),
        axes: vec![("i0".into(), "7".into())],
    }];
    let provider = HashMap::from([("eyes".to_owned(), 19)]);
    let registry = Registry::new(vec![10, 19], fields, None, provider.clone()).unwrap();
    let proofs = registry.adopted(&provider, &[]);
    assert_eq!(
        proofs,
        vec![("eyes[i0]".into(), 1, Rule::Adopted { recipe: 5, id: 19 })]
    );
    assert!(registry
        .adopted(&HashMap::from([("eyes".to_owned(), 10)]), &[])
        .is_empty());
    assert!(registry.adopted(&provider, &proofs).is_empty());
    let image = registry
        .generate(
            &Default::default(),
            &Default::default(),
            &proofs,
            &Default::default(),
        )
        .unwrap()
        .unwrap();
    let mut report = describe(&image.entries, &image.recipes);
    report.extend(
        [
            "VisionCursor50\tentry",
            "VisionPreflight50\tentry",
            "Supported\trevealer\teyes[i0]\tFixed region source.",
        ]
        .map(String::from),
    );
    let gate = crate::templates::sections(galaxy!("TransferPhases"))["checkVision"];
    let script=format!("{}\n{}\nbool UMS_AutoCheckFields(){{{gate} return true;}}\nvoid UMS_AutoCapture(){{{}}}\nvoid UMS_AutoApply(){{{}}}",image.header,image.state,image.capture.join(" "),image.restore.join(" "));
    let audit = |s: &str| transaction(&tokens(s).unwrap(), &report);
    assert_eq!(audit(&script), Ok(true));
    for event in [
        "UMSR47_Adopt(eyes[p],p,RegionFromId(19));",
        "i0=UMS_GetMappedPlayer(i0);",
        "umsr47Player[slot]!=i0",
        "UMSR47_ExternalVision();",
    ] {
        assert!(script.contains(event));
        assert!(audit(&script.replace(event, "false")).is_err());
    }
}

#[test]
fn field_link_inventory_requires_matching_restore_and_validation() {
    let (mut script, mut rows) = example(true, true);
    rows.push("MixedRect49\tregion\tstate.rect\t7\tVisRevealerCreate/2/1".into());
    super::super::rectangles::attach(&mut script, &["state.rect"].into()).unwrap();
    let audit = |s: &str, rows: &[String]| transaction(&tokens(s).unwrap(), rows);
    assert!(audit(&script, &rows).is_err());
    rows.push("VisionField54\tstate.rect".into());
    assert_eq!(audit(&script, &rows), Ok(true));
    for pattern in [
        "area==state.rect",
        "UMSR54_Restore(UMS_LoadString",
        "UMSR54_LinkValid(field54",
        "count54+=1;",
    ] {
        assert!(script.contains(pattern));
        assert!(audit(&script.replace(pattern, "tampered"), &rows).is_err());
    }
    rows.push("VisionField54\tstate.rect".into());
    assert!(audit(&script, &rows).is_err());
}

#[test]
fn retirement_counts_both_script_and_local_includes() {
    let cleanup = components::cleanup(true).unwrap();
    let local = format!("void UMSR50_RememberRelease(revealer h);\n{cleanup}");
    let script = tokens("void UMSR50_RememberRelease(revealer h){}").unwrap();
    let check = |files: Vec<&str>| retirement(&script, files, &cleanup);
    assert!(check(vec![&local]).is_ok());
    assert!(check(vec![]).is_err());
    assert!(check(vec![&local, &local]).is_err());
    assert!(check(vec![&local.replace("VisRevealerDestroy(h);", "")]).is_err());
}

#[test]
fn no_extra_mutation_between_validation_and_commit() {
    for timed in [true, false] {
        for table in [true, false] {
            let (script, rows) = example(timed, table);
            let audit = |s: &str| transaction(&tokens(s).unwrap(), &rows);
            assert_eq!(audit(&script), Ok(true));
            let original = "umsr47Top=total;";
            assert!(script.contains(original));
            assert!(audit(&script.replace(original, "umsr47Top=total; Destroy();")).is_err());
            assert!(audit(&format!("{script}\nvoid More(){{UMSR47_LoadVision();}}")).is_err());
            assert!(
                audit(&script.replace("UMSR47_SaveVision();", "// UMSR47_SaveVision();\n"))
                    .is_err()
            );
        }
    }
}

#[test]
fn recipes_are_canonical_and_each_claim_has_one_owner() {
    let (_, mut rows) = example(false, false);
    let ok = |r: &[String]| Inventory::parse(r).is_ok();
    assert!(ok(&rows));
    rows.push(rows[0].clone());
    assert!(!ok(&rows));
    rows.pop();
    for row in [
        "VisionRetired50\trec[i0].emit[i1]\t5,4",
        "VisionEmpty50\tother",
        "VisionGrid50\tx[i0][j]\t1\t2,4\t0",
    ] {
        rows.push(row.into());
        assert!(!ok(&rows));
        rows.pop();
    }
}

#[test]
fn repeated_includes_and_cursor_calls_are_not_deduplicated() {
    let helper = galaxy!("VisionOwners").to_string();
    assert_eq!(cursor(std::slice::from_ref(&helper), Some(0)), Ok(1));
    assert!(cursor(&[helper.clone(), helper.clone()], None).is_err());
    assert!(cursor(&[helper, "VisRevealerLastCreated();".into()], None).is_err());
}

#[test]
fn count_only_authored_calls_and_check_the_cliff_argument() {
    let area = |s: &str| area_routes(&[galaxy!("VisionDuration50").into(), s.into()], true);
    let count = area("UMSR50_Reveal(1,F(2,3),t[0],false); VisRevealArea(1,r,0,true);").unwrap();
    assert_eq!(
        (count["managed"], count["cliffs"], count["native"]),
        (1, 1, 1)
    );
    assert!(area("UMSR50_Reveal(1,r,0,true);").is_err());
    assert!(area("UMSR50_Reveal(1,,0,false);").is_err());
    assert!(area(" // UMSR50_Reveal(1,r,0,false);").is_err());
    assert!(table_writes(&["DataTableSetRevealer(true,key,h);".into()], false).is_err());
}
