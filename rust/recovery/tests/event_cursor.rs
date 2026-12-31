//! Exercise the real Recovery tree and the emitted statements. No widget
//! natives are present, including when a stale ID is reused by another menu.
use rquickjs::{CatchResultExt, Context, Runtime};
use std::path::Path;
use ums_galaxy::transfer::{event_cursor, Phase, Plan};
use ums_recovery::{
    frontend::Frontend,
    query::{Cache, Policy, Session},
};

const SOURCE: &str = r#"
int clicked; int player; trigger gate;
void InitGlobals(){clicked=c_invalidDialogControlId;}
bool Receiver(bool testConds,bool runActions){
    int choice;
    while(true){
        TriggerWaitForTrigger(gate,true);
        choice=clicked;
        if(choice==button){return true;}
    }
}
bool Producer(bool testConds,bool runActions){
    if(testConds){if(!((active==true))){return false;}}
    if(!runActions){return true;}
    clicked=EventDialogControl();
    player=EventPlayer();
    return true;
}
void Init(){
    gate=TriggerCreate("Producer");
    TriggerAddEventDialogControl(gate,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
}
"#;

#[test]
fn click_message_is_not_a_widget() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let read = |name: &str| std::fs::read_to_string(root.join("catalog").join(name)).unwrap();
    let frontend = Frontend::load(
        &root.join("frontend/recovery"),
        &read("sdk_types.json"),
        &read("signatures.json"),
    )
    .unwrap();
    let mut session = Session::new(frontend.bundle("project").unwrap(), false);
    let cache = Cache::default();
    let mut analyze = |src: &str, inc: &str| {
        let raw = session
            .tree(&cache, Policy::Memory, src.to_owned())
            .unwrap();
        let tree = serde_json::from_str(&raw).unwrap();
        event_cursor::collect(["clicked"].into_iter(), src, &tree, [inc].into_iter()).unwrap()
    };
    let path = "clicked";
    for altered in [
        SOURCE.replace("WaitForTrigger(gate", "WaitForTrigger(other"),
        SOURCE.replace("choice=clicked", "Wait(1.0,0);choice=clicked"),
        SOURCE.replace("player=EventPlayer", "Wait(1.0,0);player=EventPlayer"),
        SOURCE.replace("if(choice", "Use(choice);if(choice"),
        SOURCE.replace("if(!runActions)", "if(active){return true;}if(!runActions)"),
        SOURCE.replace("Producer\"", "Other\""),
        SOURCE.replace(
            "player=EventPlayer",
            "clicked=EventDialogControl();player=EventPlayer",
        ),
    ] {
        assert!(analyze(&altered, "").is_empty(), "{altered}");
    }
    assert!(analyze(SOURCE, "void External(){Use(clicked);}").is_empty());
    let events = analyze(SOURCE, "");
    let event = &events[path];
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    // Run the fixture's producer and actual comparison after each restore.
    let mut script = SOURCE
        .split_once("bool Receiver")
        .unwrap()
        .1
        .split_once("void Init()")
        .unwrap()
        .0
        .to_string();
    script = format!("function Receiver{script}")
        .replace("bool Producer", "function Producer")
        .replace("bool testConds,bool runActions", "testConds,runActions")
        .replace("int choice;", "let choice;");
    for (phase, name) in [(Phase::Save, "save"), (Phase::Prepare, "restore")] {
        let row = plan.row(path, "Control", vec![], phase).unwrap();
        let step = event.step(&row).unwrap();
        let mut lines = row.begin();
        lines.extend(row.finish(&step.code).unwrap());
        script += &format!("function {name}(){{let k; {} }}", lines.join("\n"));
        if row.save() {
            script += &format!(
                "function valid(){{let k; {} return true; }}",
                step.checks.join("\n")
            );
        }
    }
    script += r#"
    let clicked, bank=new Map(), error='', player, button, gate=5, active=true, count=0;
    function EventDialogControl(){return button;}
    function EventPlayer(){return 2;}
    function TriggerWaitForTrigger(t,flag){
      if(t!==gate || !flag || ++count>1)throw Error('wrong dispatch');
      Producer(true,true);
    }
    const IntToString=String, libA55E0401_gv_ums_src=0, libA55E0401_gv_ums_sec=0;
    function UMS_SaveInt(k,v){bank.set("I"+k,v);}
    function UMS_LoadInt(k){return bank.get("I"+k)||0;}
    function UMS_SaveString(k,v){bank.set("S"+k,v);}
    function UMS_LoadString(k){return bank.get("S"+k)||"";}
    function UMSX_BankKeyExists(src,sec,key){return bank.has(key);}
    function DataTableSetString(_,k,v){error=k;}
    for(let i=-1;i<99;i++){
        clicked=i;save();clicked=i+1;
        if(!valid())throw Error("preflight");
        restore();if(clicked!==i || error)throw Error("rollback");
        button=i+9;count=0;player=0;
        if(!Receiver(true,true)||count!==1||clicked!==button||player!==2)throw Error("click");
    }
    let [a,b]=bank.keys();
    for(let key of [a,b]){
        const v=bank.get(key);
        bank.delete(key);if(valid())throw Error("missing payload");bank.set(key,v);
    }
    bank.set(a,42);if(valid())throw Error("damaged payload");
    restore();if(error!=="UMS.VerifyError")throw Error("missing failure");
    "#;
    let vm = Runtime::new().unwrap();
    Context::full(&vm)
        .unwrap()
        .with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
