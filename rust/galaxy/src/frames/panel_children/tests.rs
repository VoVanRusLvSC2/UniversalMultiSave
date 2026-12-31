use super::*;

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
