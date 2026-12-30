//! Synthetic closed group. The second branch labels teams, not the
//! occupants of seats 1 and 2. Every marker still belongs to one player.
use super::*;
use crate::{
    inventory::widget_sites::{
        address, panels::tables::discover, Assignments, Sites, State, Syntax,
    },
    transfer::registered::{
        panels::{hosts::Inventory, Plan},
        Slot,
    },
};
fn source() -> String {
    let labels = |slot: &str| {
        ["names","scores"].map(|field|format!(r#"
       libNtve_gf_CreateDialogItemLabel(host,100,20,c_anchorTop,0,20,IntToText({slot}),Color(100,100,100),false,2.0);
       {field}[{slot}]=DialogControlLastCreated();
       libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Normal",PlayerGroupAll());"#)).join("\n")
    };
    let marker = r#"
       libNtve_gf_CreateDialogItemImage(host,20,20,c_anchorTop,2,20,StringToText(""),"mark.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
       markers[p]=DialogControlLastCreated();
       DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),false);
       DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupSingle(p),true);"#;
    let branch = |name: &str, header: &str, body: &str| {
        format!(
            r#"
      void {name}() {{
        playergroup g;
        int p;
        if (host!=c_invalidDialogId) {{ DialogDestroy(host); }}
        DialogCreate(200,100,c_anchorCenter,0,0,true);
        host=DialogLastCreated();
        pages[2]=DialogLastCreated();
        libNtve_gf_CreateDialogItemLabel(host,100,20,c_anchorTop,0,0,StringToText("{name}"),Color(100,100,100),false,2.0);
        {header}
        g=PlayerGroupActive();
        p=-1;
        while(true) {{
            p=PlayerGroupNextPlayer(g,p);
            if(p<0) {{break;}}
            {body}
        }}
      }}"#
        )
    };
    format!("// 🎯\nint host;int[3] pages;int[5] names;int[5] scores;int[5] markers;playergroup[3] teams;\n{}\n{}",
        branch("solo","",&format!("{}{marker}",labels("p"))),
        branch("team",&format!("{}{}",labels("1"),labels("2")),&format!("if ((PlayerGroupHasPlayer(teams[1],p)==true)) {{{marker}}} else {{{marker}}}")))
}
fn bind(src: &str) -> (Inventory, String) {
    let mut syntax = Syntax::default();
    let mut state = State::default();
    let mut assignments = Assignments::default();
    let mut edits = Sites::new();
    let mut suffix = Sites::new();
    let ts = crate::tokens(src).collect::<Result<Vec<_>, _>>().unwrap();
    for (i, t) in ts.iter().enumerate() {
        if !matches!(t.text, "DialogLastCreated" | "DialogControlLastCreated")
            || ts[i - 1].text != "="
        {
            continue;
        }
        let role = if t.text == "DialogLastCreated" {
            "Dialog"
        } else {
            "Control"
        };
        let mut field = ts[i - 2].text.to_string();
        let mut axes = vec![];
        if field == "]" {
            if role == "Dialog" {
                field = format!("{}[{}]", ts[i - 5].text, ts[i - 3].text);
                state.cells.insert(field.clone());
            } else {
                field = format!("{}[]", ts[i - 5].text);
                axes.push(ts[i - 3].text.to_string());
            }
        }
        let prefix = format!(
            "UMSL47_Claim({},{},",
            address(&field, role, &axes),
            role == "Control"
        );
        assignments
            .claims
            .insert(t.start, (ts[i + 2].end, prefix.clone()));
        syntax
            .registrations
            .push((field.clone(), role.into(), t.start));
        state.claimed.insert(field);
        edits.insert(t.start, prefix + "UMSL47_");
        edits.insert(ts[i + 2].end, ")".into());
    }
    let tables = discover(src, &syntax, &state, &assignments, &[], &mut suffix);
    edits.extend(suffix);
    let mut result = src.to_owned();
    for (pos, text) in edits.into_iter().rev() {
        result.insert_str(src.char_indices().nth(pos).unwrap().0, &text);
    }
    (
        Inventory {
            tables,
            ..Default::default()
        },
        result,
    )
}
#[test]
fn variant_table_rejects_unpaired_writers_and_escapes() {
    let src = source();
    assert_eq!(bind(&src).0.tables.len(), 1);
    for bad in [
        src.replacen("pages[2]", "pages[1]", 1),
        src.replace("scores[2]", "scores[1]"),
        src.replacen("markers[p]", "names[p]", 1),
        src.replacen("PlayerGroupSingle(p)", "PlayerGroupSingle(1)", 1),
        src.replacen(
            "host=DialogLastCreated();",
            "host=DialogLastCreated(); DialogCreate(100,100,c_anchorTop,0,0,true);",
            1,
        ),
        format!("{src} void extra() {{ Escape(scores[1]); }}"),
        format!("{src} void extra() {{ int other=host; }}"),
        format!("{src} void extra() {{ DialogDestroy(host); }}"),
    ] {
        assert!(bind(&bad).0.tables.is_empty(), "{bad}");
    }
}
#[test]
fn variant_table_checks_lowered_phases_and_header_claims() {
    let (inventory, include) = bind(&source());
    let mut plan = Plan::default();
    let mut fields = vec![];
    let mut save = String::new();
    let mut prepare = String::new();
    let mut report = vec![];
    for path in ["host", "pages[2]", "names[i0]", "scores[i0]", "markers[i0]"] {
        let control = path.ends_with("[i0]");
        let role = if control { "Control" } else { "Dialog" };
        let axes = if control {
            vec![("i0".into(), "5".into())]
        } else {
            vec![]
        };
        let slot = Slot {
            kind: role.into(),
            ..Default::default()
        };
        let id = if control {
            grid_key(path).unwrap()
        } else {
            format!("\"{}\"", binding_key(path, role))
        };
        for (writing, block) in [(true, &mut save), (false, &mut prepare)] {
            if control {
                block.push_str("i0=0;while(i0<5){");
            }
            block.push_str(&format!("k={id};"));
            block.push_str(&slot.guard(
                &format!("UMSL47_Widget(k,{path},{control},{writing});"),
                path,
                writing,
            ));
            if control {
                block.push_str("i0+=1;}");
            }
        }
        fields.push((path.into(), role.into(), axes));
        plan.slots.insert(path.into(), slot);
        report.push(format!(
            "DirectClaim48\t{role}\t{path}\tConstructor result with generation check"
        ));
        if path != "pages[2]" {
            report.push(format!("Partial\t{role}\t{path}\tAST registered instances. No reconstruction route. Restore requires a surviving registered instance."));
        }
    }
    let out = inventory
        .emit(&mut plan, &fields, &Default::default(), &Default::default())
        .unwrap();
    assert_eq!(out.signatures.len(), 1);
    let key = binding_key("host", "Dialog");
    report.extend(plan.notes);
    let code=format!("{}\n{}\nvoid UMS_AutoSave(){{{} {save}}} void UMS_AutoPrepareFields(){{{} {prepare} {}}} bool UMS_AutoCheckFields(){{{} return true;}} bool UMSX_Prepare(){{UMSX_EndLayout();{} return true;}}",
        galaxy!("PanelSeats50"),out.code.join("\n"),guard(&key,0),guard(&key,2),guard(&key,3),plan.preflight.join("\n"),plan.verify.join("\n"));
    super::super::finalize(std::slice::from_ref(&code), &mut report).unwrap();
    assert_eq!(
        report
            .iter()
            .filter(|r| r.starts_with("Supported\t"))
            .count(),
        4
    );
    verify_includes(&report, [include.as_str()]).unwrap();
    let broken = include.replace("H2_0", "H1_0");
    assert!(verify_includes(&report, [broken.as_str()]).is_err());
    for bad in [
        code.replace("i0<5", "i0<4"),
        code.replace("Table51", "Other51"),
        code.replace("UMSP51_NewCell", "Other"),
        code.replace(&guard(&key, 2), ""),
        code.replace("pages[2]=UMSL47_Claim", "pages[1]=UMSL47_Claim"),
    ] {
        assert_ne!(bad, code);
        assert!(super::super::verify(&lex(&bad).unwrap(), &report).is_err());
    }
}
