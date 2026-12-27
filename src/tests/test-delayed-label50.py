"""An anonymous countdown label must follow the original dialog across a wait."""
from pathlib import Path
import xml.etree.ElementTree as ET
import quickjs
import re

from ums_scenario.analysis.globals import ScriptState
from ums_scenario.analysis.widget_lifetime import observe_widgets
from ums_scenario.analysis.delayed_labels import retain_labels
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.waits import expand_waits
from ums_scenario.verification.widget_factory import verify_frame_controls

source = """// non-BMP 🚀
int gv_panel;
trigger gt_Show;
bool gt_Show_Func(bool testConds, bool runActions) {
    int lv_left=5;
    int lv_i;
    // Actions
    if (!runActions) {return true;}
    DialogCreate(80,60,c_anchorTop,0,0,true);
    gv_panel = DialogLastCreated();
    DialogSetImageVisible(DialogLastCreated(),false);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),80,60,c_anchorTop,0,0,IntToText(lv_left),ColorWithAlpha(0,0,0,0),false,2.0);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Style",PlayerGroupAll());
    for (lv_i=0;lv_i<5;lv_i+=1) {
        libNtve_gf_SetDialogItemText(DialogControlLastCreated(),IntToText(lv_left),PlayerGroupAll());
        lv_left -= 1;
        Wait(1.0,c_timeGame);
    }
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.8,100.0);
    Wait(1.0,c_timeGame);
    return true;
}
void Start(){gt_Show=TriggerCreate("gt_Show_Func");}
void End(){DialogDestroy(gv_panel);}
"""
files = {Path("labels.galaxy"): source}
state = ScriptState()
observe_widgets("", files, state)
local, = state.control_locals["gt_Show_Func"]
_, together, (child,) = state.scalar_widgets["gv_panel"]
parent, alone, _ = state.scalar_widgets[child]
assert parent == "gv_panel"
assert "Wait(" not in together and "lv_left" not in together
assert "StringToText(" in alone and "DialogCreate(" not in alone
assert source != next(iter(files.values()))
root = ET.fromstring("<TriggerData><Root/></TriggerData>")
_, runtime, report = expand_waits(root, "", local_files=files, control_locals=state.control_locals)
assert report.count("WaitControl48") == 1, report
stream = list(tokens(runtime))
assert verify_frame_controls(stream,pairs(stream),report.splitlines()) == 1
assert "SetDialogItemText("+local in runtime and "FadeTransparency("+local in runtime
assert local+"=0;" in runtime
evidence = report.splitlines() + state.warnings + [
    "ScalarWidgetFactory\tDialog\tgv_panel\tFactory",
    f"ScalarWidgetFactory\tControl\t{child}\tFactory",
]
assert verify_frame_controls(stream,pairs(stream),evidence)==1
for broken in [runtime.replace(local+"=0;", ""),runtime.replace(local+"="+child+";",local+"=0;")]:
    altered=list(tokens(broken))
    try:
        verify_frame_controls(altered,pairs(altered),evidence)
    except ValueError as exc:
        assert "delayed label" in str(exc)
    else:
        raise AssertionError("corrupt label accepted")
print("PASS suspended updates use a typed frame handle until the final fade")

for invalid in [
    source.replace("lv_left -= 1;", "AnotherControl();"),
    source.replace("80,60,c_anchorTop", "lv_left,60,c_anchorTop"),
    source.replace("int gv_panel;", "int gv_panel; void Bad(){Escape(gv_panel);}"),
    source.replace("IntToText(lv_left)", "Unknown()"),
    source.replace("DialogDestroy(gv_panel);", "gv_panel=DialogLastCreated();"),
    source + "void DialogLastCreated(){}",
]:
    assert retain_labels(invalid, []) == (invalid, {}, [])
assert retain_labels(source, ["int gv_panel;"]) == (source, {}, [])

start = runtime.index("bool UMSW_Run1() {")
worker = runtime[start:runtime.index("\n}",start)+2].replace("bool UMSW_Run1","function UMSW_Run1")
worker = re.sub(r"(?m)^    (?:int|fixed) ", "    let ", worker)
vm = quickjs.Context()
vm.eval("""
let serial=100, gv_panel, label, owner, lastPanel, lastLabel, errors=[], writes=[], creations=0;
const gt_Show=1,c_anchorTop=1,PlayerGroupAll=()=>1,ColorWithAlpha=()=>0,StringToText=String,IntToText=String;
const UMS_IsLoading=()=>false, UMSX_Held=()=>false, UMSW_Claim=()=>1;
const uwStep=[0,1], uwDeadline=[0,1], uwDatacontrol1=[], uwDataint1=[], uwDataint2=[];
const UMSW_Park=()=>1,UMSW_Sleep=()=>true,GameGetMissionTime=()=>0;
const UMSL47_DialogLastCreated=()=>lastPanel,UMSL47_DialogControlLastCreated=()=>lastLabel;
const DialogLastCreated=()=>lastPanel, DialogControlLastCreated=()=>lastLabel;
const UMSL47_Claim=(key,kind,id)=>id;
function DialogCreate(){creations++;return lastPanel=++serial;}
function libNtve_gf_CreateDialogItemLabel(id,w,h,a,x,y,text){
    if(id!==gv_panel || text!=="") throw Error("unsafe constructor");
    owner=id; return label=lastLabel=++serial;
}
function DialogSetImageVisible(){}
function DialogSetVisible(){}
function libNtve_gf_SetDialogItemStyle(id,style){if(id!==label||style!=="Style")throw Error("style");}
function libNtve_gf_SetDialogItemText(id,value){if(id!==label)throw Error("wrong label");writes.push(value);}
function DialogControlFadeTransparency(id){if(id!==label)throw Error("wrong fade");writes.push("fade");}
function DataTableSetString(g,key,value){throw Error(value);}
"""+"let "+child+";function together(){"+together+"}function alone(){"+alone+"}"+worker)
vm.eval("""
for(let i=0;i<100;i++){
    together();
    if(i%2===0)alone();
    if(owner!==gv_panel)throw Error("lost parent");
    uwDatacontrol1[1]=label;
    uwDataint1[1]=3;
    uwDataint2[1]=1;
    lastLabel=++serial;
    lastPanel=++serial;
    writes=[];
    UMSW_Run1();
    if(writes.join()!=="3,2,1,fade" || uwDatacontrol1[1]!==0 || creations!==i+1)
        throw Error("unexpected continuation");
}
""")
print("PASS 100 recreated countdowns with unrelated last-created IDs and consumed handle clearing")

# Resume directly inside a second loop after an unrelated world action.
# Its earlier reward and the first loop must not run a second time.
twice = source.replace("    return true;", """
    ChangeWorld();
    Wait(1.0,c_timeGame);
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.8,0.0);
    for(lv_i=0;lv_i<3;lv_i+=1) {
        Wait(1.0,c_timeGame);
        libNtve_gf_SetDialogItemText(DialogControlLastCreated(),IntToText(lv_left),PlayerGroupAll());
        lv_left -= 1;
    }
    return true;""")
assert not retain_labels(twice, [])[1]
for expression in ["NewWidget();","DialogCreate(1,1,c_anchorTop,0,0,true);","ChangeWorld();"]:
    assert not retain_labels(twice+"void ChangeWorld(){"+expression+"}", [])[1]
twice += 'void ChangeWorld(){WaterSetState("High",2.0,0);}'
state = ScriptState()
files = {Path("labels.galaxy"):twice}
observe_widgets("",files,state)
assert child in state.registered_effects
root=ET.fromstring("<TriggerData><Root/></TriggerData>")
_, code, log = expand_waits(root,"",local_files=files,control_locals=state.control_locals)
assert log.count("WaitControl48")==1,log
start=code.index("bool UMSW_Run1() {")
resume=code[start:code.index("\n}",start)+2].replace("bool UMSW_Run1","function UMSW_Run1")
resume=re.sub(r"(?m)^    (?:int|fixed) ", "    let ", resume)
vm.eval(resume)
vm.eval("""
function ChangeWorld(){throw Error("repeated world action");}
for(let i=0;i<100;i++){
    together();
    uwStep[1]=4;
    uwDatacontrol1[1]=label;
    uwDataint1[1]=2;
    uwDataint2[1]=1;
    lastLabel=++serial;
    writes=[];
    UMSW_Run1();
    if(writes.join()!=="2,1")throw Error("lost second countdown");
}
""")
print("PASS second loop resumes x100 without repeating world actions, unknown helpers excluded")
