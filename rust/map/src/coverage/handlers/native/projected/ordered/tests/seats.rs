use super::*;
use ums_galaxy::transfer::seat_windows;

const SOURCE: &str = r#"
int[17] pages;
int[17] accept;
int[17] cancel;
bool Show(bool test,bool run){
    int slot;
    playergroup active;
    active=PlayerGroupActive();
    slot=-1;
    while(true){
        slot=PlayerGroupNextPlayer(active,slot);
        if(slot<0){break;}
        DialogCreate(1,2,3,4,5,true);
        DialogSetTitle(DialogLastCreated(),StringExternal("title"));
        pages[slot]=DialogLastCreated();
        libNtve_gf_CreateDialogItemButton(DialogLastCreated(),1,2,3,4,5,StringExternal("a"),StringExternal("b"),"");
        cancel[slot]=DialogControlLastCreated();
        libNtve_gf_CreateDialogItemButton(DialogLastCreated(),1,2,3,4,5,StringExternal("c"),StringExternal("d"),"");
        accept[slot]=DialogControlLastCreated();
    }
    return true;
}
bool Click(int i){return (EventDialogControl()==accept[i]);}
"#;

fn seats(src: &str) -> Option<Layout> {
    let syntax = Syntax::parse(src).ok()?;
    let origin = src.find("DialogCreate(")?;
    let calls = syntax
        .calls("")
        .filter(|c| c.name == "DialogCreate")
        .map(|c| json!([c.start, c.end, 0, c.name, c.spans.len()]))
        .collect::<Vec<_>>();
    let capture = |name: &str| {
        let s = src.find(&format!("{name}[slot]="))?;
        Some(s + src[s..].find("Dialog")?)
    };
    let tree = json!({"functions":[[src.find("Show(")?,src.len(),"Show"]],"calls":calls,"widgets":{
        "windowEffects":[["pages[]",1,["DialogSetPosition"],[],[]]],
        "widgetOwners":[["pages[]","Dialog",format!("#{origin}")],["accept[]","Control","pages[]"],["cancel[]","Control","pages[]"]],
        "assignmentAxes":[["pages[]",["slot"],capture("pages")?],["cancel[]",["slot"],capture("cancel")?],["accept[]",["slot"],capture("accept")?]]
    }});
    let members =
        ["accept[i0]", "cancel[i0]"].map(|s| (s.into(), ("c_triggerControlTypeButton".into(), 17)));
    proof::recover(
        &syntax,
        &tree,
        &Value::Null,
        "pages[i0]",
        17,
        members.into(),
        &Default::default(),
    )
}

#[test]
fn no_gaps_inside_the_publication() {
    let layout = seats(SOURCE).unwrap();
    assert_eq!(layout.children[0].path.as_deref(), Some("cancel[i0]"));
    for (from, to) in [
        ("cancel[slot]", "cancel[0]"),
        ("int[17] pages", "int[16] pages"),
        ("pages[slot]", "Wait(1,0);pages[slot]"),
        ("accept[slot]", "if(flag)accept[slot]"),
        ("return true;", "SaveAlias(pages[1]);return true;"),
        (
            "return true;",
            "TriggerAddEventDialogControl(t,accept[1],0);return true;",
        ),
        ("slot=-1", "slot=0"),
        ("StringExternal(\"a\")", "custom()"),
    ] {
        assert!(seats(&SOURCE.replace(from, to)).is_none(), "{from}");
    }
}

#[test]
fn confirm_delivered_recipe_and_order() {
    let layout = seats(SOURCE).unwrap();
    let f = layout.seats.as_ref().unwrap();
    let program = SOURCE
        .replace("libNtve_gf_", "UMSX_libNtve_gf_")
        .replace("pages[slot]", &format!("{}\npages[slot]", f.marker()));
    let name = format!("UMSF50_Ordered{}", layout.key());
    let mut packed = program + &layout.code();
    for pass in 0..=3 {
        packed += &format!("if(!{name}({pass})){{return UMSF54_OrderIssue({pass},\"{name}\");}}");
    }
    let rows = [
        f.receipt(),
        "Supported\tDialog\tpages[i0]\tOrdered stock roster. Active player slots.".into(),
    ];
    let check = |s: &str| {
        let syntax = Syntax::parse(s).unwrap();
        let words = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
        seat_windows::verify(&words, &rows)
    };
    check(&packed).unwrap();
    for (a, b) in [
        ("cancel[umsOrderedIndex]", "accept[umsOrderedIndex]"),
        ("pages[slot]", "pages[2]"),
        ("DataTableGetBool", "Other"),
        ("PlayerGroupActive", "Other"),
    ] {
        assert!(check(&packed.replace(a, b)).is_err(), "{a}");
    }
}

#[path = "../../../../../../../../recovery/tests/support/galaxy_functions.rs"]
mod galaxy_functions;

#[test]
fn replay_sparse_player_dialogs() {
    let layout = seats(SOURCE).unwrap();
    let mut script = String::new();
    galaxy_functions::append(
        &mut script,
        template!("OrderedWindow50"),
        &["UMSF50_OrderedChild"],
    );
    galaxy_functions::append(
        &mut script,
        &layout.code(),
        &[&format!("UMSF50_Ordered{}", layout.key())],
    );
    script += &concat!(include_str!("panel.js"), include_str!("seats.js"))
        .replace("@marker", &layout.seats.as_ref().unwrap().marker())
        .replace("@panel", &layout.key())
        .replace("@first", &binding_key("cancel[i0]", "Control"))
        .replace("@second", &binding_key("accept[i0]", "Control"));
    let mut session = ums_recovery::query::Session::new(String::new(), false);
    assert_eq!(
        session.probe(&script).unwrap().1,
        ums_recovery::Scalar::Boolean(true)
    );
}
