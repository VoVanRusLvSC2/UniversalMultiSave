import quickjs
from ums_scenario.fields import generate
from ums_scenario.waits import wait_worker
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.compiler.control_copies import render
from ums_scenario.presentation import binding_key

source = """int gv_page;
int gv_pic;
int gv_copy;
trigger gt_open;
bool gt_open_Func(bool testConds,bool runActions){
    // Actions
    if (!runActions) {return true;}
    Wait(0.1,c_timeGame);
    DialogCreate(300,100,c_anchorCenter,0,0,true);
    Wait(0.0,c_timeGame);
    gv_page=DialogLastCreated();
    DialogControlCreate(gv_page,c_triggerControlTypeImage);
    Wait(0.0,c_timeGame);
    gv_pic=DialogControlLastCreated();
    Wait(0.0,c_timeGame);
    libNtve_gf_SetDialogItemImage(gv_pic,"Image.dds",PlayerGroupAll());
    DialogControlSetSize(gv_pic,PlayerGroupAll(),300,100);
    DialogSetImageVisible(gv_page,false);
    return true;
}
void Copy(){gv_copy=gv_pic;}
void InitGlobals(){gv_copy=c_invalidDialogControlId;}
void gt_open_Init(){
    gt_open=TriggerCreate("gt_open_Func");
    TriggerAddEventMapInit(gt_open);
}
void InitTriggers(){gt_open_Init();}
void InitMap(){InitGlobals();InitTriggers();}
"""

def build(text, includes=()):
    state=ScriptState(include_names=set(includes))
    worker=wait_worker("gt_open",text.split("runActions){")[1].split("\n}")[0],1,text,
                       staging={},staged_bindings=state.staged_bindings)[0]
    return generate(text,(),(),expanded=True,transformed=worker,scripts=state)

code,report=build(source)
claim="Supported\tControl\tgv_copy\tPrivate control copy of gv_pic"
assert claim in report and "UMSX_CheckStartupImage47" in code
assert "UMS_RegisterControl(k,gv_copy)" not in code
for change in ["Other(gv_copy);", "gv_copy=0;", "gv_copy=gv_pic;", "int gv_copy;"]:
    assert claim not in build(source+"void Escape(){"+change+"}")[1]
assert claim not in build(source,["gv_copy"])[1]
print("PASS private copies require one scalar writer, no escapes or library references")

parts = [render(mode,"gv_copy","gv_pic") for mode in ("Save","Check","Prepare")]
for part in parts:
    assert code.count(part)==1
vm=quickjs.Context()
vm.eval("""
let gv_copy,gv_pic,issue,bank={},c_invalidDialogControlId=-1;
function UMS_SaveInt(k,v){bank[k]=v;}
function UMS_LoadInt(k){return bank[k]||0;}
function DataTableSetString(_,k,v){issue=k;}
function save(){"""+parts[0]+"""}
function check(){"""+parts[1]+"""return true;}
function prepare(){"""+parts[2]+"""}
""")
vm.set("child",binding_key("gv_pic","Control")+"Child")
vm.set("copyKey",binding_key("gv_copy","Control")+"Copy")
vm.eval("""
for(let i=0;i<100;i++){
    issue="";
    gv_pic=10+i;
    let before=[-1,0,gv_pic][i%3];
    gv_copy=before;
    bank[child]=2;
    save();
    if(issue || !check()) throw Error("save");
    gv_pic=1000+i;
    gv_copy=12345;
    prepare();
    if(issue || gv_copy!==(before>0?gv_pic:before)) throw Error("stale handle");
    gv_copy=gv_pic;
    save();
    bank[child]=1;
    if(check()) throw Error("source missing");
    bank[copyKey]=0;
    if(check()) throw Error("alias missing");
    issue="";
    gv_copy=gv_pic+1;
    save();
    if(issue!=="UMS.Block") throw Error("stale copy");
}
""")
print("PASS 100 control copies, fresh native handles, sentinel and zero, missing source and corrupt binding")

from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_control_copies, tokens, pairs

def audit(script):
    stream=list(tokens(script))
    return verify_control_copies(stream,pairs(stream),report.splitlines())

assert audit(code)==1
for fragment in parts:
    try:
        audit(code.replace(fragment,""))
    except ValueError as exc:
        assert "control copy" in str(exc)
    else:
        raise AssertionError(fragment)
print("PASS packed copy requires save, preflight and rebind after source creation")
