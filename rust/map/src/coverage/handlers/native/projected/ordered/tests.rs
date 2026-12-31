use super::*;
use serde_json::json;
mod choice;
mod grid;
mod seats;

const SRC: &str = r#"
trigger open;
void Bind() {
    open=TriggerCreate("Render");
    TriggerExecute(open,true,true);
}
bool Render(bool test,bool act) {
    const int top=2;
    const int step=1;
    int j;
    if (test) {
        if (!((TriggerGetExecCount(TriggerGetCurrent()) == 0))) { return false; }
    }
    if (!act) {return true;}
    j=1;
    for (; ((step>=0 && j<=top)||(step<0 && j>=top)); j+=step) {
        DialogCreate(1,2,0,0,0,true);
        view.page[j]=DialogLastCreated();
        libNtve_gf_CreateDialogItemImage(DialogLastCreated(),1,1,1,1,1,"","",1,true,null,1);
        libNtve_gf_CreateDialogItemButton(DialogLastCreated(),1,1,1,1,1,"","","");
        view.pick[j]=DialogControlLastCreated();
        DialogCreate(1,2,0,0,0,true);
    }
    return true;
}
"#;

fn candidate(src: &str, change: impl FnOnce(&mut Value)) -> Option<Layout> {
    let syntax = Syntax::parse(src).unwrap();
    let start = src.find("Render(bool")?;
    let calls = syntax
        .calls("")
        .filter(|c| c.start > start && !matches!(c.name, "if" | "for"))
        .map(|c| json!([c.start, c.end, 0, c.name, c.spans.len()]))
        .collect::<Vec<_>>();
    let owner = src.find("DialogCreate(")?;
    let getter = src.find("DialogLastCreated(")?;
    let child = src.find("DialogControlLastCreated(")?;
    let mut tree = json!({
        "calls":calls,"functions":[[start,src.len(),"Render"]],
        "widgets":{
            "windowEffects":[["view.page[]",1,["DialogSetVisible"],[],[]]],
            "assignmentAxes":[["view.page[]",["j"],getter],["view.pick[]",["j"],child]],
            "widgetOwners":[["view.page[]","Dialog",format!("#{owner}")]]
        }
    });
    let triggers = json!({"fixed":[["open","Render"]],
        "report":["Supported\ttrigger\topen\tSingle startup binding Render, no subscriptions. Callback, enabled and logical counters checked."]});
    change(&mut tree);
    proof::recover(
        &syntax,
        &tree,
        &triggers,
        "view.page[i0]",
        3,
        BTreeMap::from([(
            "view.pick[i0]".to_string(),
            ("c_triggerControlTypeButton".to_owned(), 3),
        )]),
        &Default::default(),
    )
}

#[test]
fn one_shot_indexed_dialog_keeps_anonymous_and_named_order() {
    let layout = candidate(SRC, |_| {}).unwrap();
    let worker = SRC.replace("libNtve_gf_", "UMSX_libNtve_gf_");
    let marks = layout.locate(&Syntax::parse(&worker).unwrap()).unwrap();
    assert_eq!(marks.len(), 1);
    assert!(marks[0].1.contains("IntToString(j)"));
    assert!(worker[..marks[0].0].ends_with("true,null,1);"));
    let code = layout.code();
    assert!(
        code.find("c_triggerControlTypeImage").unwrap()
            < code.find("c_triggerControlTypeButton").unwrap()
    );
    assert!(code.contains("view.pick[umsOrderedIndex]=DataTableGetInt("));
    assert!(code.contains("UMSX_DialogDestroy(view.page[umsOrderedIndex]);"));
    Syntax::parse(&code).unwrap();
    Syntax::parse(template!("OrderedWindow50")).unwrap();
    assert!(layout
        .locate(&Syntax::parse(&worker.replace("ItemImage", "ItemButton")).unwrap())
        .is_none());
}

#[test]
fn partial_lifetime_or_conditional_children_must_keep_the_fallback() {
    for (from, to) in [
        ("open,true,true", "open,false,true"),
        ("top=2", "top=3"),
        ("step=1", "step=2"),
        ("== 0", "== 1"),
        (
            "libNtve_gf_CreateDialogItemButton",
            "Wait(1,0); libNtve_gf_CreateDialogItemButton",
        ),
        (
            "libNtve_gf_CreateDialogItemImage",
            "if (flag) libNtve_gf_CreateDialogItemImage",
        ),
        ("libNtve_gf_CreateDialogItemImage", "Unknown"),
    ] {
        assert!(candidate(&SRC.replace(from, to), |_| {}).is_none(), "{to}");
    }
    assert!(candidate(SRC, |tree| tree["widgets"]["invalidWrites"] =
        json!(["view.page[]"]))
    .is_none());
    assert!(
        candidate(SRC, |tree| tree["widgets"]["windowEffects"][0][1] =
            json!(2))
        .is_none()
    );
    assert!(
        candidate(SRC, |tree| tree["widgets"]["assignmentAxes"][1][1] =
            json!(["other"]))
        .is_none()
    );
}
