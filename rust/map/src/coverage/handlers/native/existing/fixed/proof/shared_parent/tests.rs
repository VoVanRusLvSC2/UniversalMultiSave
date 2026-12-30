use super::*;
use serde_json::json;
use ums_galaxy::calls::Syntax;

const SOURCE: &str = r#"
Record state;
trigger first;
trigger second;
trigger buttons;
trigger clicked;
bool done=false;
void Variables() {
    state.box=c_invalidDialogId;
    state.picks[j]=c_invalidDialogControlId;
    state.open=c_invalidDialogControlId;
    state.caption=c_invalidDialogControlId;
}
bool A(bool test,bool act) {
    if (!act) {return true;}
    DialogCreate(100,50,1,1,1,true);
    state.box=DialogLastCreated();
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    libNtve_gf_CreateDialogItemButton(state.box,1,1,1,1,1,"","","");
    state.open=DialogControlLastCreated();
    return true;
}
bool B(bool test,bool act) {
    if (!act) {return true;}
    DialogCreate(300,90,1,1,1,true);
    state.box=DialogLastCreated();
    return true;
}
bool C(bool test,bool act) {
    if (!act) {return true;}
    libNtve_gf_CreateDialogItemButton(state.box,1,1,1,1,1,"","","");
    state.picks[0]=DialogControlLastCreated();
    libNtve_gf_SetDialogItemColor(DialogControlLastCreated(),Color(0,0,0),PlayerGroupAll());
    libNtve_gf_CreateDialogItemButton(state.box,1,1,1,1,1,"","","");
    state.picks[1]=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemLabel(state.box,1,1,1,1,1,"",Color(0,0,0),false,2);
    state.caption=DialogControlLastCreated();
    return true;
}
bool D(bool test,bool act) {
    int code;
    code=EventDialogControl();
    if (code==state.picks[0]) {return true;}
    if (code==state.picks[1]) {return true;}
    if (EventDialogControl()==state.open) {return true;}
    libNtve_gf_SetDialogItemText(state.caption,"",PlayerGroupAll());
    return true;
}
void RegisterA() {first=TriggerCreate("A"); TriggerAddEventMapInit(first);}
void RegisterB() {second=TriggerCreate("B"); TriggerAddEventMapInit(second);}
void RegisterC() {buttons=TriggerCreate("C"); TriggerAddEventMapInit(buttons);}
void RegisterD() {clicked=TriggerCreate("D"); TriggerAddEventDialogControl(clicked,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);}
void Register() {RegisterA();RegisterB();RegisterC();RegisterD();}
void Library() {if (done) {return;} done=true; Variables(); Register();}
void InitMap() {Library();}
"#;

fn test(source: &str, what: &str) -> Option<StaticChild> {
    let s = Syntax::parse(source).unwrap();
    let mut funcs = vec![];
    let mut calls = vec![];
    let mut assign = vec![];
    let mut owners = vec![];
    for c in s.calls("") {
        if c.index > 0 && matches!(s.items[c.index - 1].text, "bool" | "void") {
            if let Some(last) = funcs.last_mut() {
                let v: &mut Value = last;
                v[1] = json!(c.start);
            }
            funcs.push(json!([c.start, source.len(), c.name]));
        } else if c.name != "if" {
            calls.push(json!([
                c.start,
                c.end,
                funcs.len() - 1,
                c.name,
                c.spans.len()
            ]));
            if c.name.ends_with("LastCreated") && s.items[c.index - 1].text == "=" {
                let array = s.items[c.index - 2].text == "]";
                let k = if array {
                    "state.picks[]".to_string()
                } else {
                    format!("state.{}", s.items[c.index - 2].text)
                };
                let arg = if array {
                    json!([s.items[c.index - 3].text])
                } else {
                    Value::Null
                };
                if k != "state.box" {
                    owners.push(json!([k, "Control", "state.box"]));
                }
                assign.push(json!([k, arg, c.start]));
            }
        }
    }
    let tree = json!({"errors":[],"calls":calls,"functions":funcs,
        "widgets":{"assignmentAxes":assign,"widgetOwners":owners,
            "windowEffects":[["state.box",2,["DialogSetVisible"],[],["BinaryExpression"]]],
            "controlEffects":[["state.picks[]",[],[],["D"],[],["libNtve_gf_SetDialogItemColor"]],
            ["state.open",[],[],["D"],[],[]],["state.caption",[],["libNtve_gf_SetDialogItemText"],[],[],[]]]}});
    let init = json!([]);
    let index = Index::new(source, &tree, &init)?;
    index.static_child(what, if what.contains('[') { 2 } else { 1 }, &Names::new())
}
#[test]
fn parent_is_the_instance_alive_at_publication() {
    assert_eq!(test(SOURCE, "state.open").unwrap().width, 100);
    assert_eq!(test(SOURCE, "state.picks[i0]").unwrap().width, 300);
    let caption = test(SOURCE, "state.caption").unwrap();
    assert_eq!(caption.width, 300);
    assert_eq!(caption.kind, LABEL);
}
#[test]
fn ambiguity_is_not_a_stable_parent() {
    for (from, to) in [
        ("300,90", "100,50"),
        ("RegisterC();", "if (flag) {RegisterC();}"),
        ("RegisterC();", "RegisterC();RegisterC();"),
        ("state.picks[1]=", "state.picks[0]="),
        ("state.picks[0]=", "state.picks[j]="),
        ("c_invalidDialogControlId,c_trigger", "state.open,c_trigger"),
        ("code=EventDialogControl();", "code=Other();"),
        ("state.box,1,1", "other.box,1,1"),
        ("code=Event", "use(state);code=Event"),
        ("code=Event", "DialogDestroy(state.box);code=Event"),
        ("code=Event", "TriggerExecute(buttons,true,true);code=Event"),
    ] {
        assert!(
            test(&SOURCE.replace(from, to), "state.picks[i0]").is_none(),
            "{to}"
        );
    }
}
