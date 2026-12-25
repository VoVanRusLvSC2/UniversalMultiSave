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
blend=source.replace("DialogSetImageVisible(", """libNtve_gf_SetDialogItemBlendMode(gv_pic,c_triggerBlendModeAdd,PlayerGroupAll());
    DialogSetImageVisible(""")
assert claim in build(blend)[1]
for hidden in ["PlayerGroupAll","libNtve_gf_SetDialogItemBlendMode","c_triggerBlendModeAdd"]:
    assert claim not in build(blend,includes=[hidden])[1]
assert claim in build(blend,includes=["c_triggerBlendModeNormal"])[1]
for bad in ("int c_triggerBlendModeAdd;"+blend,blend.replace("c_triggerBlendModeAdd","NextMode()"),
            blend.replace("c_triggerBlendModeAdd,PlayerGroupAll()", "c_triggerBlendModeAdd,UnknownGroup()")):
    assert claim not in build(bad)[1]
panel="Supported\tDialog\tgv_page\tPrivate startup window"
code,report=build(source)
assert claim in report and panel in report,report[:670]
assert code.count("UMSX_CheckStartupImage47(k,gv_pic);")==1
for x,y in [("-30","0"),("12","-270"),("-1","-2")]:
    shifted=source.replace("c_anchorCenter,0,0",f"c_anchorCenter,{x},{y}")
    trace={}
    emitted=wait_worker("gt_open","// Actions\n"+shifted.split("runActions){")[1].split("\n}")[0],
                        1,shifted,staging={},staged_bindings=trace)[0]
    generated, rows=build(shifted,trace)
    assert claim in rows and panel in rows
    for script in (emitted,generated):
        assert f"c_anchorCenter,{x},{y}" in script.replace(" ","")
for dynamic in ("-NextOffset()", "-lv_unknown", "-1.5"):
    assert claim not in build(source.replace("c_anchorCenter,0,0",f"c_anchorCenter,0,{dynamic}"))[1]
print("PASS signed dialog offsets persist in constructor and resume worker, invalid offsets excluded")
for trace in [{},{1:("gt_open",(("gv_page",False),))},{1:("gt_open",(("gv_pic",True),))},
              {1:("gt_other",bindings[1][1])}]:
    assert claim not in build(source,trace)[1]
for extra in ["void Use(){Pass(gv_pic);}","void Use(){DialogControlDestroy(gv_pic);}",
              "void Use(){DialogControlSetPositionRelative(gv_pic,PlayerGroupAll(),c_anchorTop,other,c_anchorTop,0,0);}",
              "void Use(){DialogSetTitle(gv_page,StringToText(\"A\"));}",
              "void Use(){TriggerExecute(gt_open,true,false);}"]:
    assert claim not in build(source+extra)[1]
assert claim not in build(source,includes=["gv_pic"])[1]
for bad in [
    source.replace("DialogSetImageVisible", "Other(); DialogSetImageVisible"),
    source.replace("c_triggerControlTypeImage","c_triggerControlTypePanel"),
    source.replace("Wait(0.1,c_timeGame);","Wait(Calculate(),c_timeGame);"),
    source.replace("DialogSetImageVisible", "DialogControlFadeTransparency(gv_pic,PlayerGroupAll(),Compute(),0.0);DialogSetImageVisible"),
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
let hasFade=false, target=80, left=2, now=37;
const UMS_LoadBool=k=>k.endsWith("F")?hasFade:true,UMS_LoadString=k=>k==="au1Image"?expected:"blue";
const UMS_LoadReal=k=>k.endsWith("F")?80:k.endsWith("left")?2:37;
const DataTableGetFixed=(_,k)=>k.endsWith("D")?left:k.endsWith("S")?now:target;
const DataTableValueExists=(_,k)=>k.startsWith("UMS.fade.")?hasFade:seen,DataTableGetString=(_,k)=>k==="UMS.ui.41.2Image"?texture:"blue";
function DataTableSetString(_,k,msg){if(k!=="UMS.VerifyError")throw Error();fail=msg;}
""")
vm.eval(re.sub(r"(?m)^    (int|string|fixed) ","    let ",galaxy("CheckStartupImage").replace(
    "void UMSX_CheckStartupImage47(string key,int id)","function UMSX_CheckStartupImage47(key,id)").replace(
    "void UMSX_CheckStartupButton47(string key,int id)","function UMSX_CheckStartupButton47(key,id)").replace(
    "void UMSX_CheckStartupChild47(string key,int id,int expected)","function UMSX_CheckStartupChild47(key,id,expected)")))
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
from ums_scenario.analysis.actions import route_observers
packed=route_observers(handoff)
code=route_observers(code)
audit(packed+"\n"+code)
handoff=packed
try:
    audit(packed+"\n"+code+"\nvoid Later(){DialogControlFadeTransparency(gv_pic,PlayerGroupAll(),3.0,100.0);}")
except ValueError as exc:
    assert "Untracked startup image write" in str(exc)
else:
    raise AssertionError("unobserved fade accepted")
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

for seconds in [0,2]:
    suffix=f"void Later(){{DialogControlFadeTransparency(gv_pic,PlayerGroupSingle(2),{seconds}.0,80.0);}}"
    _,result=build(source+suffix)
    assert claim in result and ("Estimated\tControl.Fade\tgv_pic" in result)==bool(seconds)
vm.eval("""
seen=true;width=300;hasFade=true;
for (let i=0;i<100;i++) {
    fail="";target=80;left=2;now=37;UMSX_CheckStartupImage47("a",id);if(fail)throw Error(fail);
    if(i%3===0)target++;else if(i%3===1)left++;else now++;
    UMSX_CheckStartupImage47("a",id);if(!fail.includes("transition"))throw Error("missed drift");
}
""")
print("PASS startup image x100, player-specific fade duration, current value and endpoint")

# Use the actual Galaxy fade functions with distinct Bool/Real bank channels.
# A target of zero must not erase the Bool marking an existing transition.
from pathlib import Path
from tracked_source import tracked_source
src=tracked_source()
runtime=quickjs.Context()
runtime.eval("""
let stamp=0, uxReplayed=0, uxSkipped=0, uxHeld=false, c_maxPlayers=3, c_playerTypeUser=1,c_playerStatusActive=1;
let c_triggerControlTypeImage=3, journal={}, bank={}, problem="", transitions=[];
const GameGetMissionTime=()=>stamp, IntToString=String;
const UMS_GetMappedPlayer=p=>3-p,PlayerType=q=>1,PlayerStatus=q=>1;
const DataTableGetFixed=(_,k)=>journal[k]??0,DataTableSetFixed=(_,k,v)=>journal[k]=v;
const DataTableValueExists=(_,k)=>k in journal,DataTableValueRemove=(_,k)=>delete journal[k];
const DataTableGetString=(_,k)=>journal[k],DataTableSetString=(_,k,v)=>problem=v;
const UMS_SaveReal=(k,v)=>bank["R"+k]=v,UMS_SaveBool=(k,v)=>bank["B"+k]=v;
const UMS_LoadReal=k=>bank["R"+k]??0, UMS_LoadBool=k=>k.endsWith("F")?bank["B"+k]??false:true;
const UMS_LoadInt=k=>k.endsWith("Type")?4:100,UMS_LoadString=k=>"";
const DialogControlGetType=id=>3,DialogControlGetWidth=()=>100,DialogControlGetHeight=()=>100;
const DialogControlFadeTransparency=(id,pg,time,target)=>transitions.push([id,pg[0],time,target]);
const PlayerGroupSingle=p=>[p],PlayerGroupHasPlayer=(group,p)=>group.includes(p);
""")
for name in ("UMSX_FadeValue","UMSX_MarkFade","UMSX_Fade","UMSX_HoldControl","UMSX_FadeIO","UMSX_CheckStartupChild47","UMSX_CheckStartupImage47"):
    part=galaxy("CheckStartupImage") if name.endswith("47") else src
    body=re.search(r"(?ms)^\w+ "+name+r"\(([^)]*)\) (\{.*?^\})",part)
    args=",".join(arg.split()[-1] for arg in body[1].split(","))
    runtime.eval("function "+name+"("+args+")"+re.sub(r"(?m)^( +)(int|fixed|string|bool) ",r"\1let ",body[2]))
runtime.eval("""
for(let i=0;i<100;i++){
    bank={};journal={};transitions=[];stamp=10;uxHeld=false;problem="";
    UMSX_Fade(11,[1],0,100);
    UMSX_Fade(11,[1],8,0);
    stamp=13;
    UMSX_FadeIO("au1","UMS.fade.11.1",11,[1],true);
    UMSX_FadeIO("au2","UMS.fade.11.2",11,[2],true);
    stamp=25;UMSX_Fade(50,[1,2],20,93);
    uxHeld=true;stamp=47;
    for(let p=1;p<=2;p++){
        const q=3-p;
        journal["UMS.ui.50."+q+"Image"]="";
        UMSX_FadeIO("au"+p,"UMS.fade.50."+q,50,[q],false);
    }
    UMSX_CheckStartupImage47("a",50);
    if(problem || journal["UMS.fade.50.2S"]!==62.5 || "UMS.fade.50.1" in journal)
        throw Error(problem||"seat rollback");
    uxHeld=false;UMSX_HoldControl(50,false);
    if(transitions.at(-1).join()!=="50,2,5,0")throw Error("resume");
    stamp=49;
    if(UMSX_FadeValue("UMS.fade.50.2")!==37.5)throw Error("elapsed time");
}
""")
print("PASS emitted fade and verification x100, zero target, absent seat, held restore and continued curve")

from check_compiled import verify_stock_panels
later="""
string[16] gv_choice;
void Move(int p){
    DialogControlSetPosition(gv_pic,PlayerGroupSingle(p),c_anchorCenter,100000,0);
    libNtve_gf_SetDialogItemImage(gv_pic,gv_choice[p],PlayerGroupSingle(p));
}
"""
code,report=build(source+later)
assert claim in report and "StagedPosition\tControl\tgv_pic" in report
packed=route_observers(handoff+"\n"+code+"\n"+later)
assert packed.count("gv_choice[p]")==1 and "gv_choice[p]" not in code
assert "gv_choice[i0]=UMS_LoadString(k);" in code
def check_position(script):
    audit(script)
    stream=list(tokens(script))
    assert verify_stock_panels(stream,pairs(stream),report.splitlines())==1
check_position(packed)
for a,b in (("UMSX_CheckStock47(k,gv_pic);",""),("UMSX_StockPosition47(gv_pic);",""),
            ("UMSX_DialogControlSetPosition(gv_pic","DialogControlSetPosition(gv_pic"),
            ("UMSX_libNtve_gf_SetDialogItemImage(gv_pic","libNtve_gf_SetDialogItemImage(gv_pic")):
    try: check_position(packed.replace(a,b))
    except ValueError: continue
    raise AssertionError(a)
print("PASS staged player artwork expression evaluated once, missing capture, layout readback and raw setters rejected")
