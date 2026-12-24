from ums_scenario.fields import generate
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.waits import wait_worker
from ums_scenario.analysis.actions import route_observers
from pathlib import Path
import quickjs,re,sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_startup_ui,tokens,pairs

source="""int gv_page;
int gv_pic;
int gv_buy;
trigger gt_open;
bool gt_open_Func(bool testConds,bool runActions){
    int lv_width;
    // Variable Initialization
    lv_width=300;
    if (!runActions) {return true;}
    Wait(0.1,c_timeGame);
    DialogCreate(300,100,c_anchorCenter,0,0,true);
    Wait(0.0,c_timeGame);
    gv_page=DialogLastCreated();
    DialogControlCreate(gv_page,c_triggerControlTypeImage);
    Wait(0.0,c_timeGame);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,0);
    gv_pic=DialogControlLastCreated();
    Wait(0.0,c_timeGame);
    libNtve_gf_SetDialogItemImage(gv_pic,"Image.dds",PlayerGroupAll());
    DialogControlSetSize(gv_pic,PlayerGroupAll(),lv_width,100);
    DialogSetImageVisible(gv_page,false);
    libNtve_gf_CreateDialogItemButton(gv_page,lv_width,60,c_anchorTop,0,0,StringToText(""),StringExternal("Buy"),"");
    Wait(0.0,c_timeGame);
    gv_buy=DialogControlLastCreated();
    DialogControlFadeTransparency(gv_buy,PlayerGroupAll(),0.0,100.0);
    DialogSetVisible(gv_page,PlayerGroupAll(),false);
    return true;
}
void gt_open_Init(){
    gt_open=TriggerCreate("gt_open_Func");
    TriggerAddEventMapInit(gt_open);
}
void InitTriggers(){gt_open_Init();}
void InitMap(){InitTriggers();}
"""
trace={}
body=source.split("runActions){")[1].split("\n}")[0].replace("    if (!runActions) {return true;}","    // Actions\n    if (!runActions) {return true;}")
worker=wait_worker("gt_open",body,1,source,staging={},staged_bindings=trace)[0]
assert trace=={1:("gt_open",(("gv_page",False),("gv_pic",True),("gv_buy",True)))},trace
def build(text,bindings=trace):
    state=ScriptState()
    state.staged_bindings.update(bindings)
    return generate(text,(),(),expanded=True,transformed=worker,scripts=state)
code,report=build(source)
claim="Staged private startup"
assert report.count(claim)==2 and "Private startup window with 2 controls" in report,report[:890]

for broken in (source+"void X(){Other(gv_buy);}",
               source.replace("lv_width=300","lv_width=Other()"),
               source.replace("StringExternal(\"Buy\")","Unknown()"),
               source.replace("DialogSetVisible(gv_page,PlayerGroupAll()", "DialogSetVisible(gv_page,Unknown()"),
               source.replace("DialogControlFadeTransparency","Other")):
    assert claim not in build(broken)[1]
edges=trace[1][1]
for links in (edges[:-1], edges[::-1], (*edges,edges[0])):
    assert claim not in build(source,{1:("gt_open",links)})[1]
def audit(script):
    stream=list(tokens(script))
    verify_startup_ui(stream,pairs(stream),report.splitlines())
code=route_observers(code)
packed=route_observers(worker)+"\n"+code
audit(packed)
for token in ("UMSX_CheckStartupButton47(k,gv_buy);","gv_buy=uwHandoffNew;"):
    try: audit(packed.replace(token,""))
    except ValueError: continue
    raise AssertionError(token)
print("PASS staged family requires every handoff in order, closed constructors and paired observers")

# Run the emitted preparation pass and button constructor. The image is
# always present. Alternate a checkpoint before and after the second child.
from ums_scenario.presentation import binding_key
button=binding_key("gv_buy","Control")
vm=quickjs.Context()
vm.eval("""
let gv_page=5,gv_pic=6,gv_buy=0,c_invalidDialogControlId=0,c_anchorTop=1;
let uid=10, created=0,removed=0, checked=0, live=false, wrong=false, issue="";
const UMS_LoadBool=k=>!k.endsWith("F"),UMS_LoadInt=k=>k.endsWith("Child")?(k===BUTTON+"Child"&&!live?1:2):k.endsWith("Type")?3:k.endsWith("W")?300:60;
const DialogControlGetDialog=id=>5,UMS_RegisterControl=()=>{},UMSL47_ForgetControl=()=>{};
function DialogControlDestroy(id){if(id!==gv_buy)throw Error();removed++;}
function UMSX_libNtve_gf_CreateDialogItemButton(parent,w,h,a,x,y,tooltip,caption){
    if(parent!==5||w!==300||h!==60||caption!=="Buy")throw Error();
    created++;return ++uid;
}
const DialogControlLastCreated=()=>uid,StringExternal=s=>s,StringToText=s=>s;
const DataTableSetString=(_,k,v)=>issue=v,UMSX_Control=()=>{};
const UMSX_CheckStartupImage47=()=>{},c_triggerControlTypeButton=2,c_triggerControlTypeImage=3;
const c_maxPlayers=2,UMS_GetMappedPlayer=p=>p,PlayerType=()=>1,PlayerStatus=()=>1,c_playerTypeUser=1,c_playerStatusActive=1;
const IntToString=String,DialogControlGetType=()=>wrong?3:2,DialogControlGetWidth=()=>300,DialogControlGetHeight=()=>60;
const DataTableValueExists=()=>false;
""".replace("let gv_page",f'const BUTTON="{button}";let gv_page'))
for name in ["UMSX_Child"+button,"UMSX_CheckStartupChild47","UMSX_CheckStartupButton47","UMS_AutoPrepareFields"]:
    start=code.index("void "+name+"(")+len("void "+name+"(")
    op=code.index("{",start)
    stream=list(tokens(code[op:]))
    block=code[op:op+stream[pairs(stream)[0]].end]
    params=code[start:code.index(")",start)]
    args=",".join(arg.split()[-1] for arg in params.split(",") if arg)
    vm.eval("function "+name+"("+args+")"+re.sub(r"(?m)^( +)(int|fixed|string|bool) ",r"\1let ",block))
vm.eval("""
for(let i=0;i<100;i++){
    live=true;UMS_AutoPrepareFields();UMS_AutoPrepareFields();
    if(issue || gv_buy!==uid || created!==i+1)throw Error(JSON.stringify({issue,gv_buy,uid,created,i}));
    live=false;UMS_AutoPrepareFields();UMS_AutoPrepareFields();
    if(issue || gv_buy!==0 || removed!==i+1 || gv_pic!==6)throw Error("future child");
}
live=true;wrong=true;UMS_AutoPrepareFields();
if(!issue.includes("type mismatch"))throw Error("missed substitution");
""")
print("PASS generated sibling restore x100, retire future button and recreate once, reject type drift")

for value in ["(20+(70*4))","(380-80)"]:
    calculated=source.replace("lv_width=300","lv_width="+value)
    built,claims=build(calculated)
    assert claims.count(claim)==2
    assert value in built.replace(" ","")
for value in ["ReadSize()","(20+Call())","lv_width+1","(300/0)"]:
    assert claim not in build(source.replace("lv_width=300","lv_width="+value))[1]
print("PASS staged family uses bounded immutable dimension expressions and rejects unknown reads")
