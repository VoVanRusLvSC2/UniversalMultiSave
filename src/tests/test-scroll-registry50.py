"""Anonymous labels must use the control registry across game sessions."""
from ums_scenario.analysis.scroll_labels import publish_scroll_labels
from ums_scenario.analysis.frame_controls import FrameControls, FrameBindings
from ums_scenario.compiler.worker import wait_worker

source = """int gv_panel;
bool gt_Move_Func (bool testConds, bool runActions) {
    // Variable Declarations
    int lv_y;
    // Variable Initialization
    // Actions
    if (!runActions) { return true; }
    Wait(0.5,c_timeGame);
    DialogCreate(300,200,c_anchorCenter,0,0,true);
    gv_panel = DialogLastCreated();
    DialogSetImageVisible(DialogLastCreated(),false);
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),300,200,c_anchorCenter,0,1200,StringExternal("Story"),ColorWithAlpha(0,0,0,0),false,2.0);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Style",PlayerGroupAll());
    DialogSetVisible(gv_panel,PlayerGroupAll(),true);
    lv_y = 1;
    while (lv_y < 60) {
        DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorCenter,0,lv_y);
        Wait(0.03,c_timeReal);
        lv_y += 1;
    }
    DialogDestroy(gv_panel);
    return true;
}
"""


def check(text):
    changed=publish_scroll_labels(text,())
    assert changed!=text
    assert publish_scroll_labels(changed,())==changed
    controls=FrameControls.from_sources([changed])
    field,=controls.controls
    assert changed.index("int "+field+";") < changed.index("bool gt_Move_Func")
    assert field.startswith("gv_umsScroll50_")
    slots=FrameBindings()
    code=wait_worker("gt_Move_Func", changed.split("{",1)[1].rsplit("}",1)[0],1,
                     code=changed, frame_controls=controls, inferred_slots=slots)[0]
    assert slots.steps=={1:{field:(2,)}}
    (alias,slot,parent),=slots[1]
    assert slot=="uwDatacontrol1" and parent==field
    assert alias+"="+slot+"[uwSlot];" in code
    assert slot+"[uwSlot]="+alias+";" in code
    assert "DialogControlSetPosition("+alias+"," in code
    assert "uwScrollControl" not in code
    return field


# Worker discovery precedes the final choice of codec. Mixed families must
# never require a Child record for an otherwise valid live-only reference.
from ums_scenario.compiler.frames import SCROLL_CHECKS, bind_scroll_checks
from ums_scenario.presentation import binding_key
slots = ("ScrollSlot50\t1\tuwDatacontrol1\tfirst\t2,4\n"
         "ScrollSlot50\t2\tuwDatacontrol1\tsecond\t3\n")
runtime = SCROLL_CHECKS + "\nUMSW48_ValidControlKey(k);"
bound = bind_scroll_checks(runtime, slots, "ChildPresence48\tControl\tfirst\tpanel\n")
assert binding_key("first", "Control") in bound and binding_key("second", "Control") not in bound
assert "step==2" in bound and "step==4" in bound and "step==3" not in bound
assert "UMSW48_ValidControlKey" in bound and SCROLL_CHECKS not in bound
assert bind_scroll_checks(runtime, slots, "").strip() == "UMSW48_ValidControlKey(k);"


field=check(source)
for bad in (source.replace('StringExternal("Story")', 'StoryFactory()'),
            source.replace("Style\",PlayerGroupAll()", "Style\",Unsafe()"),
            source.replace("lv_y = 1;", "lv_y = Start();"),
            source.replace("gv_panel,PlayerGroupAll()", "gv_other,PlayerGroupAll()"),
            source.replace("lv_y = 1;", "CreateNewLabel(); lv_y = 1;"),
            source.replace("lv_y < 60","Advance()"),
            source+source[source.index("bool gt_Move"):].replace("gt_Move","gt_Other")):
    assert publish_scroll_labels(bad,())==bad
assert publish_scroll_labels(source,["int "+field+";"])==source
assert publish_scroll_labels(source,["void Wait(){}"])==source
# Constructor replay must stop before any loop or local frame transfer.
from ums_scenario.compiler.dialogs import project_families
counted=source.replace("while (lv_y < 60)", "for (; lv_y < 60; lv_y += 1)").replace("        lv_y += 1;", "")
bound=publish_scroll_labels(counted,())
recipe=project_families(bound)[0]["gv_panel"]
assert "DialogCreate(" in recipe and field+" = DialogControlLastCreated();" in recipe
assert "Wait(" not in recipe and "lv_umsScroll50_" + field.split("_")[-1]+" =" not in recipe
assert "DialogControlSetPosition(" not in recipe and "DialogDestroy(" not in recipe
assert "gv_panel" not in project_families(bound.replace("lv_y < 60","Advance()"))[0]
record=counted.replace("int gv_panel;", "struct Panel { int lv_frame; };\nPanel gv_ui;").replace("gv_panel","gv_ui.lv_frame")
record=record.replace("DialogSetVisible(gv_ui.lv_frame,PlayerGroupAll()", "DialogSetVisible(DialogLastCreated(),gv_audience")
published=publish_scroll_labels(record,())
builders, children, _=project_families(published)
assert "gv_ui.lv_frame" in builders and len(children)==1
parent, child=next(iter(children.values()))
assert parent=="gv_ui.lv_frame" and "SetDialogItemStyle" in child
assert "Wait(" not in child and "DialogControlSetPosition(" not in child
assert not project_families(published.replace("lv_y < 60", "Next()"))[1]
print("Verified scroll frame uses a control key and reconstruction excludes timed actions")

from widget_vm48 import install
from ums_scenario.templates import galaxy
import quickjs

vm=quickjs.Context()
install(vm,galaxy("ScrollSlot50"))
vm.eval("""
let store={},failure="";
function UMS_LoadString(k){return store[k]??""}
function UMS_LoadInt(k){return store[k]??0}
function DataTableSetString(g,k,v){failure=k}
function test(key,state,active,expected){
    failure="";
    store={slot:key,captionChild:state};
    if (UMSF50_ScrollSlot("slot","caption",active)!==expected ||
        failure!==(expected?"":"UMS.Block")) throw Error("wrong scrolling binding");
}
test("-",2,false,true);
test("caption",2,true,true);
test("other",2,true,false);
test("caption",2,false,false);
test("-",2,true,false);
test("",2,true,false);
test("caption",1,true,false);
test("caption",0,true,false);
""")

# Exercise the compiled helpers with a former label ID now owned by a
# different widget. Geometry comes from a mock native UI on a remapped seat.
install(vm,galaxy("ChildPresence48"))
install(vm,galaxy("StockPosition"))
index_code=galaxy("ControlIndex")
install(vm,index_code[index_code.index("void UMSW_ResetButtons"):])
vm.eval("""
let uwButtonIds=[],uwButtonKeys=[],uwButtonCount=0;
const c_maxPlayers=3,c_playerTypeUser=1,c_playerStatusActive=1;
const c_triggerControlTypeCheckBox=4,c_triggerControlTypePanel=6;
let current=0,offset=0;
// Simulate an existing label without constructor or panel markers.
function UMSX_LayoutKey(id,p){return "UMS.pos."+id+"."+p;}
function DataTableValueExists(global,key){
    if(key===UMSX_LayoutKey(current,2)+"PanelSet")return false;
    if(!key.startsWith("UMS.absoluteMenu.") && !key.startsWith("UMS.ctor."))throw Error(key);
    return false;
}
const UMS_LoadBool=k=>!!store[k],IntToString=String,StringToInt=Number;
const StringWord=(value,pos)=>value.split(" ")[pos-1];
const UMS_GetMappedPlayer=p=>3-p,PlayerType=p=>1,PlayerStatus=p=>1;
function ensure(id,p){if(id!==current || p!==2)throw Error("wrong widget or seat")}
function DialogControlGetDialog(id){return id===current?9:99}
function DialogControlGetType(id){return 5}
function UMSX_StandardControl(id){return true}
function UMSX_UIFlags(id,p){ensure(id,p);return 15}
function DialogControlIsFullDialog(id,p){return false}
function DialogControlGetWidth(id,p){return 300}
function DialogControlGetHeight(id,p){return 200}
function DialogControlGetRelativeControl(id,p){return 0}
function DialogControlGetAnchor(id,p){return 1}
function DialogControlGetOffsetX(id,p){return 0}
function DialogControlGetOffsetY(id,p){ensure(id,p);return offset}
for(let n=1;n<=100;n++){
    UMSW_ResetButtons();
    UMSW_Track("caption",n);
    offset=800-n;
    store={slot:UMSW_Key(n),captionChild:2,windowLive:true,captionSeats48:3,
           captionu1Type:6,captionu1Flags:15,captionu1full:1,captionu1HasW:true,
           captionu1W:300,captionu1H:200,captionu1pos:"1 0 0 "+offset};
    failure="";
    if(!UMSF50_ScrollSlot("slot","caption",true) ||
       !UMSF48_CheckChildRecord("caption","window")) throw Error("preflight");
    UMSW_ResetButtons();
    current=n+200;
    UMSW_Track("foreign",n);
    UMSW_Track("caption",current);
    const id=UMSW_Button(store.slot);
    if(id!==current || !UMSF48_CheckChildBinding("caption",id,9)) throw Error("binding");
    UMSX_CheckStock47("caption",id);
    if(failure) throw Error("placement");
    offset--;
    UMSX_CheckStock47("caption",id);
    if(failure!=="UMS.VerifyError") throw Error("missed offset mismatch");
    if(UMSF48_CheckChildBinding("caption",id,99)) throw Error("foreign parent");
    store.windowLive=false;
    if(UMSF48_CheckChildRecord("caption","window")) throw Error("missing parent");
}
""")
print("Checked 100 scroll bindings, remapped seats, stale handles and incorrect offsets")

# Only a direct one-shot dispatch can retire the entire window on rollback.
from ums_scenario.compiler.dialogs import project_families
from ums_scenario.templates import galaxy
from ums_scenario.verification.builder_surfaces import verify_scroll_windows
from ums_scenario.parser.lexer import tokens, pairs

startup = galaxy("RetainDialog")+source.replace("DialogDestroy(gv_panel);","UMSL47_HideDialog(gv_panel);")+"""
trigger gt_Start;
trigger gt_Move;
void InitGlobals(){gv_panel=c_invalidDialogId;}
bool gt_Start_Func(bool testConds,bool runActions){
    TriggerExecute(gt_Move,true,true);
    return true;
}
void InitMap(){
    InitGlobals();
    gt_Move=TriggerCreate("gt_Move_Func");
    gt_Start=TriggerCreate("gt_Start_Func");
    TriggerAddEventMapInit(gt_Start);
}
"""
claims = {}
game = publish_scroll_labels(startup, (), claims)
member, = claims


def startup_windows(code):
    result = {}
    project_families(code, conditional=result, scroll=claims)
    return result


assert startup_windows(game)=={"gv_panel":["gt_Start_Func","gt_Start",[member],"gt_Move","gt_Move_Func"]}
for damaged in (
    game.replace("TriggerExecute(gt_Move,true,true);","TriggerExecute(gt_Move,true,false);"),
    game.replace("TriggerAddEventMapInit(gt_Start);","TriggerAddEventMapInit(gt_Move);"),
    game.replace("TriggerExecute(gt_Move,true,true);","while(true){TriggerExecute(gt_Move,true,true);}"),
    game+"void Leak(){Escape(gv_panel);}",
    game+"void Leak(){Escape("+member+");}",
    game+"void Drop(){DialogDestroyAll();}",
    game.replace(member+" = c_invalidDialogControlId;", member+";"),
    game+"void Again(){TriggerExecute(gt_Move,true,true);}",
):
    assert not startup_windows(damaged)

records = ["ScrollFrame50\tchild\tpanel\tWorker\tlocal\t1",
           "Supported\ttrigger\tjob\tSingle startup binding Worker, no subscriptions.",
           "ScrollWindow50\tpanel\tchild\tstart\tjob\tWorker"]
route = [["ConditionalWindow50","Dialog","panel","Start","start","child"]]
packed = """int child=c_invalidDialogControlId;
void Init(){uwMap[4]=start;}
bool UMSW_Run4(){return UMSW_Call(uwSlot,job,true,true);}
"""


def check_dispatch(text, inventory):
    stream = list(tokens(text))
    verify_scroll_windows(inventory, route, [t.text for t in stream], pairs(stream), packed_script=True)


check_dispatch(packed,records)
for damaged,inventory in ((packed,records[:-1]), (packed.replace("Run4","Run5"),records),
                          (packed.replace("job","other"),records), (packed.replace("c_invalidDialogControlId","0"),records)):
    try:
        check_dispatch(damaged, inventory)
    except ValueError:
        continue
    raise AssertionError("invalid scrolling dispatch")
print("PASS startup scroll closure, signed dispatch, absent sentinel and unsafe worker rejection")
