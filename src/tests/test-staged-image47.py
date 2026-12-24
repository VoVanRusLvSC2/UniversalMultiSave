"""A private image may be captured between creation and its first write."""
from ums_scenario.fields import generate
from ums_scenario.templates import galaxy
from ums_scenario.analysis.globals import ScriptState
import quickjs,re

source="""
int gv_page;
int gv_pic;
trigger gt_open;
bool gt_open_Func(bool testConds,bool runActions){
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
void gt_open_Init(){
    gt_open=TriggerCreate("gt_open_Func");
    TriggerAddEventMapInit(gt_open);
}
void InitTriggers(){gt_open_Init();}
void InitMap(){InitTriggers();}
"""
from ums_scenario.waits import wait_worker
bindings={}
handoff=wait_worker("gt_open","// Actions\n"+source.split("runActions){")[1].split("\n}")[0],
                    1,source,staging={},staged_bindings=bindings)[0]
assert bindings=={1:("gt_open",(("gv_page",False),("gv_pic",True)))}
def build(text,trace=bindings,includes=()):
    state=ScriptState(include_names=set(includes))
    state.staged_bindings.update(trace)
    return generate(text,(),(),expanded=True,transformed=handoff,scripts=state)
claim="Supported\tControl\tgv_pic\tStaged private startup image"
panel="Supported\tDialog\tgv_page\tPrivate startup window"
code,report=build(source)
assert claim in report and panel in report,report[:670]
assert code.count("UMSX_CheckStartupImage47(k,gv_pic);")==1
for trace in [{},{1:("gt_open",(("gv_page",False),))},{1:("gt_open",(("gv_pic",True),))},
              {1:("gt_other",bindings[1][1])}]:
    assert claim not in build(source,trace)[1]
for extra in ["void Use(){Pass(gv_pic);}","void Use(){DialogControlDestroy(gv_pic);}",
              "void Use(){DialogControlSetPosition(gv_pic,PlayerGroupAll(),c_anchorTop,0,0);}",
              "void Use(){DialogSetTitle(gv_page,StringToText(\"A\"));}",
              "void Use(){TriggerExecute(gt_open,true,false);}"]:
    assert claim not in build(source+extra)[1]
assert claim not in build(source,includes=["gv_pic"])[1]
for bad in [
    source.replace("DialogSetImageVisible", "Other(); DialogSetImageVisible"),
    source.replace("c_triggerControlTypeImage","c_triggerControlTypePanel"),
    source.replace("Wait(0.1,c_timeGame);","Wait(Calculate(),c_timeGame);"),
    source.replace("PlayerGroupAll()", "PlayerGroupSingle(2)"),
    source.replace('"Image.dds"', "ReadTexture()"),
    source.replace("TriggerAddEventMapInit","TriggerAddEventMapInitOther")]:
    assert claim not in build(bad)[1]
vm=quickjs.Context()
vm.eval("""
let c_maxPlayers=3,c_playerTypeUser=1,c_playerStatusActive=1,c_triggerControlTypeImage=3;
let id=41,fail="",width=300,texture="",expected="",seen=true;
const UMS_GetMappedPlayer=p=>3-p,PlayerType=q=>1,PlayerStatus=q=>1,IntToString=String;
const DialogControlGetType=i=>3,DialogControlGetWidth=(i,q)=>q===2?width:50,DialogControlGetHeight=()=>0;
const UMS_LoadInt=k=>k.endsWith("Type")?4:k.endsWith("H")?0:k==="au1W"?300:50;
const UMS_LoadBool=k=>true,UMS_LoadString=k=>k==="au1Image"?expected:"blue";
const DataTableValueExists=()=>seen,DataTableGetString=(_,k)=>k==="UMS.ui.41.2Image"?texture:"blue";
function DataTableSetString(_,k,msg){if(k!=="UMS.VerifyError")throw Error();fail=msg;}
""")
vm.eval(re.sub(r"(?m)^    (int|string) ","    let ",galaxy("CheckStartupImage").replace(
    "void UMSX_CheckStartupImage47(string key,int id)","function UMSX_CheckStartupImage47(key,id)")))
vm.eval("""
for(let i=0;i<100;i++){
    expected=texture=i%2?"red":"";
    width=300;seen=true;fail="";UMSX_CheckStartupImage47("a",id);if(fail)throw Error(fail);
    texture="future";UMSX_CheckStartupImage47("a",id);if(!fail.includes("journal"))throw Error("texture");
    fail="";texture=expected;seen=false;UMSX_CheckStartupImage47("a",id);if(!fail.includes("journal"))throw Error("missing");
    fail="";seen=true;width=299;UMSX_CheckStartupImage47("a",id);if(!fail.includes("size"))throw Error("size");
}
""")
print("PASS startup image x100, player remap, blank and missing artwork, wrong size and unsafe references")

from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_startup_ui
from ums_scenario.parser.lexer import tokens,pairs
def audit(script):
    stream=list(tokens(script))
    verify_startup_ui(stream,pairs(stream),report.splitlines())
audit(handoff+"\n"+code)
for broken in (handoff.replace("gv_page=uwHandoffNew","gv_page=0")+"\n"+code,
               handoff+"\n"+code.replace("UMSX_CheckStartupImage47(k,gv_pic);",""),
               handoff+"\n"+code.replace("UMSX_CheckStartupImage47(k,gv_pic);","UMSX_CheckStartupImage47(k,gv_pic);"*2)):
    try:
        audit(broken)
    except ValueError as exc:
        assert "image handoff" in str(exc)
    else:
        raise AssertionError("incomplete staged image accepted")
print("PASS packed startup image rejects missing parent handoff, missing and duplicate checks")
