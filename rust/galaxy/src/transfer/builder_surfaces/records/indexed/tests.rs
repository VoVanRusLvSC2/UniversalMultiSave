use super::*;
use crate::transfer::builder_surfaces::Output;

const WINDOW: &str = "panel.win";
const DECL: &str = "int offset; const int limit=2; int i;";
const CREATE: &str = "DialogCreate(64,64,c_anchorCenter,0,0,true)";
const LABEL: &str = r#"libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),30,10,c_anchorLeft,0,0,StringToText(""),Color(1,1,1),false,0.0)"#;
const BUTTON: &str = r#"libNtve_gf_CreateDialogItemButton(DialogLastCreated(),30,10,c_anchorLeft,offset,0,StringToText(""),StringToText(""),"")"#;

fn source(published: bool) -> (String, String) {
    let capture = if published {
        format!(
            r#"UMSF50_Publish("{}",panel.win,DialogLastCreated())"#,
            binding_key(WINDOW, "Dialog")
        )
    } else {
        "DialogLastCreated()".into()
    };
    let worker = format!(
        r#"Record panel;
        void InitGlobals(){{
            panel.win=c_invalidDialogId;
            panel.grid[n]=c_invalidDialogControlId;
            panel.text[n]=c_invalidDialogControlId;
        }}
        bool UMSW_Run8(){{
          int uwPc; {DECL}
          if (uwSlot>0) {{ uwPc=1; }} else {{ uwPc=0; offset=12; }}
          if (uwPc==0) {{
            {CREATE}; panel.win={capture};
            {LABEL}; panel.grid[0]=DialogControlLastCreated(); i=1;
          }}
          if (uwPc==0 || false) {{
            for (;false || (uwPc==0 && (i<=limit)); i+=1) {{
              if(uwPc==0) {{
                {BUTTON}; panel.grid[i]=DialogControlLastCreated();
                {LABEL}; panel.text[(i-1)]=DialogControlLastCreated(); offset+=8;
              }}
            }}
          }}
          if (uwPc==0) {{ libNtve_gf_SetDialogItemColor(panel.grid[1],Color(1,0,0),PlayerGroupAll()); }}
          return true;
        }}
        bool Click(){{return EventDialogControl()==panel.grid[1];}}
    "#
    );
    let guard = |n: &str| {
        format!(
            r#"if({n}<=0){{DataTableSetString(true,"UMS.VerifyError","Widget constructor failed x");return;}}"#
        )
    };
    let recipe=format!("{DECL}offset=12; {}panel.win=DialogLastCreated(); {}panel.grid[0]=DialogControlLastCreated(); i=1;
        for(;i<=limit;i+=1) {{
            {}panel.grid[i]=DialogControlLastCreated(); {}panel.text[(i-1)]=DialogControlLastCreated(); offset+=8;
        }}
        libNtve_gf_SetDialogItemColor(panel.grid[1],Color(1,0,0),PlayerGroupAll());",guard(CREATE),guard(LABEL),guard(BUTTON),guard(LABEL));
    (worker, recipe)
}

fn words(body: &str) -> Vec<&str> {
    crate::tokens(body).map(|t| t.unwrap().text).collect()
}

#[test]
fn heterogeneous_cells_use_actual_addresses_and_order() {
    let (src, recipe) = source(false);
    let mut graph = Graph::default();
    let (name, r) = Index::parse(&src)
        .unwrap()
        .indexed(WINDOW, &words(&recipe), &graph)
        .unwrap();
    assert_eq!(
        r.names(),
        [
            "panel.grid[0]",
            "panel.grid[1]",
            "panel.text[0]",
            "panel.grid[2]",
            "panel.text[1]"
        ]
    );
    let key = binding_key("panel.grid[i0]", "Control");
    assert_eq!(r.cells[0].2, format!("{key}_0"));
    assert_eq!(r.cells[1].2, format!("{key}_1"));
    assert_eq!(r.cells[0].1, "c_triggerControlTypeLabel");
    assert_eq!(r.cells[1].1, "c_triggerControlTypeButton");
    assert_eq!(
        replay(WINDOW, &words(&recipe), &words(&source(true).0)),
        Some(r)
    );
    let plan = factory(WINDOW, &words(&recipe)).unwrap();
    let mut rows=vec![
        format!("Partial\tDialog\t{WINDOW}\tUI-only builder and live controls"),
        format!("BuilderControl49\tControl\tpanel.grid[i0]\t{WINDOW}\tUMSF48_Cell{key}(i0)\tRaw48\t-"),
        format!("BuilderControl49\tControl\tpanel.text[i0]\t{WINDOW}\tc_triggerControlTypeLabel\tRaw48\t-"),
        "Supported\tControl\tpanel.grid[i0]\tmixed".into(),
        "Supported\tControl\tpanel.text[i0]\tlabel".into()
    ];
    graph.pending.insert(WINDOW.into(), 0);
    let mut out = Output::default();
    assert!(graph
        .attach_indexed(WINDOW, &name, &plan.roster, &rows, &mut out)
        .is_none());
    assert!(out.code.is_empty() && out.edits.is_empty());
    graph.builders.insert(WINDOW.into());
    graph
        .attach_indexed(WINDOW, &name, &plan.roster, &rows, &mut out)
        .unwrap();
    assert!(out
        .checks
        .iter()
        .any(|c| c.contains(&format!("\"{key}_1\",c_triggerControlTypeButton"))));
    assert!(out.code.join("\n").contains(&format!("\"{key}_2\"")));
    assert!(!plan.roster.slots_match(&rows));
    rows.push(
        "SlotEffects50\tControl\tpanel.grid[i0]\t0\t0\tc_triggerControlTypeLabel\tmake\t-\t-"
            .into(),
    );
    rows.push(
        "SlotEffects50\tControl\tpanel.grid[i0]\t1\t2\tc_triggerControlTypeButton\tmake\t-\t-"
            .into(),
    );
    assert!(plan.roster.slots_match(&rows));
    rows[6] = rows[6].replace("Button", "Label");
    assert!(!plan.roster.slots_match(&rows));
    rows.truncate(4);
    assert!(!plan.roster.checked(WINDOW, &rows));
}

#[test]
fn no_credit_for_missing_slots_suspension_or_aliases() {
    let (src, recipe) = source(false);
    for (a, b) in [
        ("i+=1", "i+=2"),
        ("offset=12", "offset=7"),
        ("offset+=8", "Wait(1,c_timeGame);offset+=8"),
        ("return true;", "SaveAlias(panel.grid[1]);return true;"),
        ("return true;", "DialogDestroy(panel.win);return true;"),
        ("panel.text[(i-1)]", "panel.text[i]"),
        ("i<=limit", "i<limit"),
    ] {
        let altered = src.replace(a, b);
        let ast = Index::parse(&altered).unwrap();
        assert!(
            ast.indexed(WINDOW, &words(&recipe), &Graph::default())
                .is_none(),
            "{a}"
        );
    }
    for (a, b) in [
        ("i-1", "i-2"),
        ("i-1", "i-0"),
        ("limit=2", "limit=99999"),
        ("Color(1,0,0)", "Mutable()"),
        ("panel.grid[i]", "panel.grid[0]"),
    ] {
        assert!(
            factory(WINDOW, &words(&recipe.replace(a, b))).is_none(),
            "{a}"
        );
    }
}
