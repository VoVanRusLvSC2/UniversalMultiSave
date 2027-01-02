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
fn terminal_list_and_sparse_peers_share_one_publication() {
    let rows = vec![
        "BuilderRows50\tControl\tpanel.options\t1\t[\"\\\"A\\\"\",\"\\\"B\\\"\"]\t0".to_string(),
    ];
    let mut graph = Graph::default();
    graph.direct_lists.insert(
        "panel.options".into(),
        super::super::lists::StaticList::from_rows(
            &rows,
            "panel.options",
            "c_triggerControlTypePulldown",
        )
        .unwrap(),
    );
    let label = LABEL.replace("DialogLastCreated()", "panel.win");
    let recipe = format!(
        r#"{CREATE};panel.win=DialogLastCreated();
        {label};panel.info[1]=DialogControlLastCreated();
        libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Large",PlayerGroupAll());
        {label};panel.info[2]=DialogControlLastCreated();
        DialogControlCreate(DialogLastCreated(),c_triggerControlTypePulldown);
        DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,20);
        DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),50,20);
        panel.options=DialogControlLastCreated();"#
    );
    let tail = r#"UMSX_AddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("A"));
        UMSX_AddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("B"));
        DialogControlSelectItem(DialogControlLastCreated(),PlayerGroupAll(),1);"#;
    let source=format!("State panel;
        void InitGlobals(){{panel.win=c_invalidDialogId;panel.info[i]=c_invalidDialogControlId;panel.options=c_invalidDialogControlId;}}
        bool UMSW_Run8(){{{recipe}{tail}return true;}}
        bool UMSW_Run9(){{int i; const int n=2; if(uwPc==0){{i=1;}} if(uwPc==0||false){{
           for(;false||(uwPc==0&&(i<=n));i+=1){{if(uwPc==0){{
              UMSX_Fade(panel.info[i],PlayerGroupAll(),1.0,100.0);
           }}}}}} return true;}}
        bool Click(){{if((DialogControlGetDialog(EventDialogControl())==panel.win)){{return true;}} return false;}}");
    let check = |s: &str| {
        Index::parse(s)
            .unwrap()
            .indexed(WINDOW, &words(&recipe), &graph)
    };
    let (_, roster) = check(&source).unwrap();
    assert_eq!(
        roster.names(),
        ["panel.info[1]", "panel.info[2]", "panel.options"]
    );
    assert_eq!(roster.unused_guards().len(), 1);
    let worker = format!("{recipe}{tail}").replace(
        "panel.win=DialogLastCreated();",
        &format!(
            r#"panel.win=UMSF50_Publish("{}",panel.win,DialogLastCreated());"#,
            binding_key(WINDOW, "Dialog")
        ),
    );
    assert_eq!(
        replay(WINDOW, &words(&recipe), &words(&worker), &rows),
        Some(roster)
    );
    assert!(replay(WINDOW, &words(&recipe), &words(&worker), &[]).is_none());
    assert!(replay(
        WINDOW,
        &words(&recipe),
        &words(&worker.replace("\"B\"", "\"A\"")),
        &rows
    )
    .is_none());
    for bad in [
        source.replace("n=2", "n=3"),
        source.replace("i=1", "i=0"),
        source.replace("i+=1", "i+=2"),
        source.replace("UMSX_Fade", "Wait(1,c_timeGame);UMSX_Fade"),
        source.replace("StringExternal(\"B\")", "StringExternal(\"C\")"),
        source.replace("GetDialog(EventDialogControl())", "GetDialog(foreign)"),
        source.replace("panel.info[i],", "panel.info[0],"),
    ] {
        assert!(check(&bad).is_none(), "{bad}");
    }
}

#[test]
fn fixed_indices_preserve_order_and_prove_holes() {
    let markup = r#"libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Small",PlayerGroupAll());
                     libNtve_gf_SetDialogItemColor(DialogControlLastCreated(),Color(0,0,1),PlayerGroupAll());"#;
    let code = format!(
        "{CREATE};DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
        panel.win=DialogLastCreated();
        {LABEL};{markup}panel.text[2]=DialogControlLastCreated();
        {LABEL};{markup}panel.text[1]=DialogControlLastCreated();"
    );
    let recipe = format!("{DECL}offset=0;{code}");
    let source = format!("Record panel;
        void InitGlobals(){{panel.win=c_invalidDialogId;panel.text[i]=c_invalidDialogControlId;}}
        bool Draw(){{{code}return true;}}
        void OnTick(){{UMSX_libNtve_gf_SetDialogItemText(panel.text[1],IntToText(n),PlayerGroupAll());}}");
    let read = |s: &str| {
        Index::parse(s)
            .unwrap()
            .indexed(WINDOW, &words(&recipe), &Graph::default())
    };
    let (callback, roster) = read(&source).unwrap();
    assert_eq!(callback, "Draw");
    assert_eq!(roster.names(), ["panel.text[2]", "panel.text[1]"]);
    assert_eq!(roster.fields["panel.text[i0]"], 3);
    let mut extended = read(&source).unwrap().1;
    for bad in [2, 65] {
        assert!(extended.literal_extent("panel.text[i0]", bad).is_none());
    }
    extended.literal_extent("panel.text[i0]", 4).unwrap();
    assert_eq!(extended.unused_guards().len(), 2);
    assert!(extended.unused_guards()[1].ends_with("_3\")"));
    assert_eq!(
        roster.unused_guards(),
        [format!(
            r#"UMSF57_UnusedRaw("{}_0")"#,
            binding_key("panel.text[i0]", "Control")
        )]
    );
    let capture = format!(
        r#"panel.win=UMSF50_Publish("{}",panel.win,DialogLastCreated());"#,
        binding_key(WINDOW, "Dialog")
    );
    let packed = code.replace("panel.win=DialogLastCreated();", &capture);
    assert_eq!(
        replay(WINDOW, &words(&recipe), &words(&packed), &[]),
        Some(roster)
    );
    for bad in [
        packed.replace("text[1]", "text[0]"),
        packed.replace("Small", "Large"),
        packed.replace("panel.win,Dialog", "other.win,Dialog"),
    ] {
        assert!(replay(WINDOW, &words(&recipe), &words(&bad), &[]).is_none());
    }
    for bad in [
        source.replace("text[1],Int", "text[0],Int"),
        source.replace("text[1],Int", "text[i],Int"),
        source.replace("return true;", "Use(DialogLastCreated());return true;"),
        source.replace("return true;", "panel.text[0]=other;return true;"),
        source.replace("text[2]", "text[1]"),
        source.replace("panel.win=Dialog", "Wait(1,c_timeGame);panel.win=Dialog"),
    ] {
        assert!(read(&bad).is_none());
    }
    for bad in [
        code.replace("text[2]", "text[1]"),
        code.replace("text[2]", "text[64]"),
        code.replace("text[2]", "text[x]"),
        code.replace("Color(0", "Color(Other()"),
        code.replace("text[2]=DialogControlLastCreated();", "text[2]=alias;"),
    ] {
        assert!(literal::matched(WINDOW, &words(&bad), &words(&bad), false, |_, _| None).is_none());
    }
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
        replay(WINDOW, &words(&recipe), &words(&source(true).0), &[]),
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
