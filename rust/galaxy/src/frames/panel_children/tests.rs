use super::*;

#[test]
fn guarded_factory_with_replacement_button_and_sparse_artwork() {
    let source = r#"
    void Build(int seat) {
        if (menu[seat].window == c_invalidDialogId) {
            DialogCreate(1,2,3,4,5,true);
            menu[seat].window=DialogLastCreated();
            libNtve_gf_CreateDialogItemImage(DialogLastCreated(),1);
            libNtve_gf_CreateDialogItemButton(DialogLastCreated(),2);
            menu[seat].close=DialogControlLastCreated();
            DialogSetVisible(DialogLastCreated(),PlayerGroupSingle(seat),true);
        }
    }
    void WithAction(int seat) {
        Build(seat);
        DialogControlDestroy(menu[seat].close);
        libNtve_gf_CreateDialogItemButton(DialogLastCreated(),3);
        menu[seat].close=DialogControlLastCreated();
        libNtve_gf_CreateDialogItemLabel(menu[seat].window,4,false,0.0);
    }
    void WithArt(int seat) {
        Build(seat);
        libNtve_gf_CreateDialogItemImage(menu[seat].window,5);
    }
    void Init(){
        hook=TriggerCreate("OnPress");
        TriggerAddEventDialogControl(hook,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
    }
    bool OnPress(bool a,bool b){
        if(EventDialogControl()==menu[EventPlayer()].close){Take();}
        return true;
    }"#;
    let inspect = |text: &str| {
        let words = tokens(text).unwrap();
        variants::derive(&Program::parse(&words).unwrap(), "menu[i0].window", true)
    };
    let (f, edits) = inspect(source).unwrap();
    assert_eq!(f.signature(), r#""IBBLI",3,"/0/3/15/19/""#);
    assert_eq!(f.buttons["menu[i0].close"], 6);
    assert_eq!(edits.len(), 6);
    // The eligibility set comes from a hash table. The insertion order of
    // names must not influence the emitted journal or its schema.
    let dual = source.replace("menu[seat].close=DialogControlLastCreated();\n        libNtve_gf_CreateDialogItemLabel",
        "menu[seat].accept=DialogControlLastCreated();\n        libNtve_gf_CreateDialogItemLabel")
        .replace("Take();","Take();} if(EventDialogControl()==menu[EventPlayer()].accept){Buy();");
    let build = |names: &[&str]| {
        let eligible = BTreeMap::from([(
            "menu[i0].window".to_owned(),
            names.iter().map(|n| format!("menu[i0].{n}")).collect(),
        )]);
        let mut map = dual.clone();
        let mut workers = String::new();
        let result = variants::install(&mut map, &mut workers, &dual, &eligible, false).unwrap();
        (
            map,
            workers,
            result
                .values()
                .map(variants::Family::note)
                .collect::<Vec<_>>(),
        )
    };
    let expected = build(&["accept", "close"]);
    assert_eq!(expected.2.len(), 3);
    for _ in 0..16 {
        assert_eq!(expected, build(&["close", "accept"]));
    }
    assert!(build(&["accept", "different"]).2.is_empty());
    assert!(build(&["close"]).2.is_empty());
    for (a, b) in [
        ("DialogCreate(", "Opaque("),
        ("menu[seat].window,4,false", "menu[seat].window,4,true"),
        ("Take();", "Take(menu[0].window);"),
        ("menu[EventPlayer()].close", "menu[1].close"),
        ("c_playerAny", "3"),
        ("DialogControlDestroy(menu[seat].close);", "Wait(1,0);"),
    ] {
        assert!(inspect(&source.replace(a, b)).is_none(), "{a}");
    }
}

const WIN: &str = "ui.pages[i0][i1]";
const BUTTON: &str = "ui.commands[i0][i1]";
const RAW: &str = r#"
void Make(int kind,int owner){
    DialogControlCreate(owner,kind);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),20,40);
}
void Setup(){
    ui.commands[i][j]=c_invalidDialogControlId;
    ui.commands[x][y]=DialogControlLastCreated();
    hook=TriggerCreate("OnClick");
    TriggerAddEventDialogControl(hook,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
}
bool OnClick(bool c,bool a) { if(EventDialogControl()==ui.commands[EventPlayer()][i]){Take();} return true; }
"#;
const WORK: &str = r#"
bool UMSW_Run8(){
  if(uwPc==0){
    ui.pages[x][y]=DialogLastCreated();
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),40,24);
    if(show){ Make(c_triggerControlTypeLabel,DialogLastCreated(),2); }
    Make(c_triggerControlTypeButton,DialogLastCreated(),3);
    ui.commands[x][y]=DialogControlLastCreated();
  }
  uwSlot=UMSW_Park(8,1,25.0,t);
  UMSW70_Pin(uwSlot,DialogLastCreated());
  return true;
}
"#;

#[test]
fn only_exclusive_windows_can_retire_their_children() {
    let source = r#"
        void Build() {
            ui.pages[i][j]=c_invalidDialogId;
            ui.pages[x][y]=DialogLastCreated();
            if(ui.pages[x][y]==DialogLastCreated()){DialogDestroy(DialogLastCreated());}
        }
        void Click() {DialogDestroy(ui.pages[EventPlayer()][slot]);}
    "#;
    let owns = |body: &str| {
        let w = tokens(body).unwrap();
        Program::parse(&w).unwrap().window(WIN).is_some()
    };
    assert!(owns(source));
    for extra in [
        "alias=ui.pages[x][y];",
        "ui.pages[x][y]=DialogLastCreated();",
        "DialogControlCreate(ui.pages[x][y],kind);",
        "AnotherBuilder(ui.pages);",
    ] {
        assert!(
            !owns(&format!("{source} void Other(){{{extra}}}")),
            "{extra}"
        );
    }
    assert!(!owns(&source.replace("==DialogLastCreated()", "==other")));
}

fn derive(src: &str, work: &str) -> Option<Builder> {
    let w = tokens(work).ok()?;
    let raw = tokens(src).ok()?;
    inspect(
        &Program::parse(&w).ok()?,
        &Program::parse(&raw).ok()?,
        "8",
        WIN,
        &Names::from([BUTTON.into()]),
        None,
    )
}

#[test]
fn branch_membership_and_button_binding_are_independent() {
    let proof = derive(RAW, WORK).unwrap();
    assert_eq!(proof.panel.recipe, "ILB");
    assert_eq!(proof.panel.required, 5);
    assert_eq!(proof.after.len(), 4);
    assert_eq!(proof.panel.trigger, "hook");
    for (from, to) in [
        (
            "DialogControlCreate(owner,kind);",
            "DialogControlCreate(owner,kind);DialogControlCreate(owner,kind);",
        ),
        ("EventDialogControl()", "EventPlayer()"),
        ("c_playerAny", "1"),
        ("ui.commands[x][y]", "escaped"),
        ("Take();", "Take(ui.commands[1][2]);"),
    ] {
        assert!(derive(&RAW.replace(from, to), WORK).is_none(), "{from}");
    }
    for (from, to) in [
        ("ui.commands[x][y]", "ui.commands[y][x]"),
        ("c_triggerControlTypeLabel", "c_triggerControlTypePanel"),
        ("if(show)", "Mutate();if(show)"),
        ("UMSW70_Pin", "Other"),
    ] {
        assert!(derive(RAW, &WORK.replace(from, to)).is_none(), "{from}");
    }
}
