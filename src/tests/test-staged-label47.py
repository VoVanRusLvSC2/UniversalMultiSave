"""Verify the emitted rollback of inherited label styles and sibling order."""
import quickjs
import re
import sys
from pathlib import Path
from ums_scenario.fields import generate
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.waits import wait_worker
from ums_scenario.analysis.actions import route_observers
from ums_scenario.presentation import binding_key
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_startup_ui,tokens,pairs

source="""int gv_dialog;
int gv_button;
int gv_title;
trigger gt_show;
bool gt_show_Func(bool testConds,bool runActions){
    // Actions
    if (!runActions) {return true;}
    Wait(0.1,c_timeGame);
    DialogCreate(300,100,c_anchorCenter,0,0,true);
    Wait(0.0,c_timeGame);
    gv_dialog=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(gv_dialog,300,30,c_anchorTop,0,0,StringExternal("Name"),Color(100,100,100),false,0.0);
    Wait(0.0,c_timeGame);
    gv_title=DialogControlLastCreated();
    Wait(0.0,c_timeGame);
    libNtve_gf_SetDialogItemStyle(gv_title,"Selected",PlayerGroupAll());
    libNtve_gf_CreateDialogItemButton(gv_dialog,300,60,c_anchorTop,0,0,StringToText(""),StringExternal("Buy"),"");
    Wait(0.0,c_timeGame);
    gv_button=DialogControlLastCreated();
    DialogSetVisible(gv_dialog,PlayerGroupAll(),false);
    return true;
}
void gt_show_Init(){
    gt_show=TriggerCreate("gt_show_Func");
    TriggerAddEventMapInit(gt_show);
}
void InitTriggers(){gt_show_Init();}
void InitMap(){InitTriggers();}
void Change(text value,playergroup seats){libNtve_gf_SetDialogItemText(gv_title,value,seats);}
"""
state=ScriptState()
worker=wait_worker("gt_show",source.split("runActions){")[1].split("\n}")[0],1,source,
                   staging={},staged_bindings=state.staged_bindings)[0]
def build(script):
    return generate(script,(),(),expanded=True,transformed=worker,scripts=state)
code,report=build(source)
claim="Staged private startup label under gv_dialog"
assert claim in report,report[:760]
code=route_observers(code)
packed=route_observers(worker)+"\n"+code
def audit(script):
    stream=list(tokens(script))
    verify_startup_ui(stream,pairs(stream),report.splitlines())
audit(packed)
for bad in (source.replace('false,0.0','true,0.2'),source.replace('Color(100','Color(Other()'),
            source.replace('"Selected"','ReadStyle()'),source+'void X(){Destroy(gv_title);}'):
    assert claim not in build(bad)[1]
parent=binding_key('gv_dialog','Dialog')
label=binding_key('gv_title','Control')
button=binding_key('gv_button','Control')

for broken in (packed.replace("UMSX_ResetSuffix"+parent+"();",""),
               packed.replace("UMSX_CheckStartupLabel47(k,gv_title);",""),
               packed.replace('UMSX_ResetLabel47("'+label+'"','UMSX_ResetLabel47("other"')):
    try: audit(broken)
    except ValueError: continue
    raise AssertionError("Corrupt staged label binding")
print("PASS localized label ownership, style reset binding and constructor checks")

vm=quickjs.Context()
vm.eval(f'const LABEL="{label}", BUTTON="{button}";')
vm.eval("""
let gv_dialog=5,gv_title=7,gv_button=8,uid=8,issue="",journal={},bank={},actions=[],stale=false;
let c_triggerControlTypeEditBox=7,c_triggerControlTypeSlider=101,c_triggerControlTypeProgressBar=102,c_invalidDialogControlId=0,c_triggerControlTypeLabel=3,c_triggerControlTypeImage=2,c_anchorTop=1;
const c_maxPlayers=3,UMS_GetMappedPlayer=p=>3-p,PlayerType=()=>1,PlayerStatus=()=>1,c_playerTypeUser=1,c_playerStatusActive=1;
const UMS_LoadInt=k=>bank[k]??0,UMS_LoadString=k=>bank[k]??"",UMS_LoadBool=k=>k.endsWith("HasW");
const DataTableGetInt=(_,k)=>journal[k],DataTableGetString=DataTableGetInt,DataTableValueExists=(_,k)=>k in journal;
const DataTableSetString=(_,k,v)=>k==='UMS.VerifyError'?issue=v:journal[k]=v,IntToString=String;
const DialogControlGetDialog=id=>id===gv_button&&stale?6:5,DialogControlGetType=()=>3;
const UMS_RegisterControl=()=>{},UMSL47_ForgetControl=()=>{};
const DialogControlDestroy=id=>actions.push(-id);
const DialogControlLastCreated=()=>uid,StringExternal=s=>s,StringToText=s=>s,Color=()=>0;
const DialogControlGetWidth=()=>300,DialogControlGetHeight=()=>30;
const key=(id,q)=>"UMS.ui."+id+"."+q+"Prop";
function UMSX_libNtve_gf_CreateDialogItemLabel(){
    uid++;actions.push("label");
    for(let q=1;q<=2;q++){journal[key(uid,q)]=16;journal[key(uid,q)+"16"]="Name";}
    return uid;
}
function UMSX_libNtve_gf_CreateDialogItemButton(){actions.push("button");return ++uid;}
const reset=()=>UMSX_ResetSuffixOWNER();
""".replace("OWNER",parent))
for name in ("UMSX_Child"+label,"UMSX_Child"+button,"UMSX_CheckStartupChild47","UMSX_ResetLabel47",
             "UMSX_CheckStartupLabel47","UMSX_ResetSuffix"+parent):
    begin=code.index(name+"(")+len(name)+1
    op=code.index("{",begin)
    stream=list(tokens(code[op:]))
    body=code[op:op+stream[pairs(stream)[0]].end]
    args=",".join(arg.split()[-1] for arg in code[begin:code.index(")",begin)].split(",") if arg)
    vm.eval("function "+name+"("+args+")"+re.sub(r"(?m)^( +)(int|fixed|string|bool) ",r"\1let ",body))
vm.eval("""
for(let i=0;i<100;i++){
    issue="";actions=[];journal={};bank={};
    const buttonPresent=i%2===0;
    bank[LABEL+"Child"]=2;bank[BUTTON+"Child"]=buttonPresent?2:1;
    for(let p=1;p<=2;p++){
        const k=LABEL+"u"+p;
        bank[k+"Type"]=4;bank[k+"W"]=300;bank[k+"H"]=30;
        bank[k+"Prop"]=p===1?272:16;
        bank[k+"Prop256"]=i%3?"Selected":"";
        journal[key(gv_title,p)]=272;
    }
    const before=gv_title, other=gv_button;
    stale=other>0;
    if(stale){
        reset();
        if(!issue.includes("parent")||actions.length)throw Error("destroyed unrelated control");
        stale=false;issue="";
    }
    reset();
    let expected=other>0?[-other,-before,"label"]:[-before,"label"];
    if(buttonPresent)expected.push("button");
    if(issue||String(actions)!==String(expected))throw Error("incorrect sibling order "+actions);
    const m=key(gv_title,2);
    journal[m]=272;journal[m+"256"]=bank[LABEL+"u1Prop256"];
    actions=[];reset();
    UMSX_CheckStartupLabel47(LABEL,gv_title);
    if(issue||actions.length)throw Error(issue||"spurious reset");
    journal[m+"256"]="wrong";
    UMSX_CheckStartupLabel47(LABEL,gv_title);
    if(!issue.includes("style mismatch"))throw Error("missed style drift");
    issue="";delete journal[m+"16"];
    UMSX_CheckStartupLabel47(LABEL,gv_title);
    if(!issue.includes("presence"))throw Error("missing text");
}
""")
print("PASS emitted style rollback x100, remapped seats, empty and inherited styles, sibling order and missing captions")

# Run the production property codec and both per-seat mutation observers
# with the engine and bank primitives replaced by deterministic test doubles.
from tracked_source import tracked_source
tracked=tracked_source()
vm.eval("""
let rendered={},libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
const PlayerGroupHasPlayer=(group,p)=>group===p;
const DataTableSetInt=DataTableSetString,DataTableSetText=DataTableSetString,DataTableGetText=DataTableGetString;
const UMS_SaveInt=(k,v)=>bank[k]=v,UMS_SaveString=UMS_SaveInt,UMS_SaveText=UMS_SaveInt,UMS_LoadText=UMS_LoadString;
const UMSX_BankKeyExists=(b,s,k)=>k.substring(5) in bank;
const DialogControlSetPropertyAsString=(id,prop,p,v)=>rendered[p+"."+prop]=v;
const DialogControlSetPropertyAsText=DialogControlSetPropertyAsString;
""")
for n,constant in enumerate(sorted(set(re.findall(r"c_triggerControlProperty\w+",tracked)))):
    vm.eval(f"const {constant}={n};")
for name in ("UMSX_ObserveText","UMSX_RememberText","UMSX_DialogControlSetPropertyAsText",
             "UMSX_ObserveString","UMSX_DialogControlSetPropertyAsString","UMSX_Properties"):
    match=re.search(r"(?ms)^void "+name+r"\(([^)]*)\) (\{.*?^\})",tracked)
    params=",".join(arg.split()[-1] for arg in match[1].split(","))
    vm.eval("function "+name+"("+params+")"+re.sub(r"(?m)^( +)(int|fixed|string|bool) ",r"\1let ",match[2]))
vm.eval("""
for(let i=0;i<100;i++){
    issue="";bank={};journal={};rendered={};
    const title=i%2?"Localized/Name":"",style=i%3?"Selected":"";
    for(let p=1;p<=2;p++){
        UMSX_DialogControlSetPropertyAsText(11,c_triggerControlPropertyText,p,p===1?title:"other");
        if(p===1) UMSX_DialogControlSetPropertyAsString(11,c_triggerControlPropertyStyle,p,style);
        UMSX_Properties("Lu"+p,"UMS.ui.11."+p,11,p,p,true);
    }
    journal={};rendered={};
    for(let p=1;p<=2;p++){
        const q=UMS_GetMappedPlayer(p);
        UMSX_Properties("Lu"+p,"UMS.ui.22."+q,22,q,q,false);
    }
    if(issue || rendered["2."+c_triggerControlPropertyText]!==title ||
        rendered["1."+c_triggerControlPropertyText]!=="other" ||
        rendered["2."+c_triggerControlPropertyStyle]!==style ||
        ("1."+c_triggerControlPropertyStyle) in rendered) throw Error("seat or property drift");
    delete bank.Lu1Prop16;
    UMSX_Properties("Lu1","UMS.ui.22.2",22,2,2,false);
    if(!issue.includes("Missing caption")) throw Error("missing text payload accepted");
}
""")
print("PASS production property codec x100, empty captions and style, fresh handles, swapped seats, missing payload")

# With a wait before publication, evaluate the price once in the worker.
# A replay of the factory must not pick up a newer value of the array.
price = '(StringExternal("Price") + (IntToText(gv_prices[0]) + StringExternal("Gold")))'
priced = "int[3] gv_prices;\n" + source.replace('StringExternal("Name")', price)
priced = priced.replace("    // Actions", """    int lv_x;
    int lv_width;
    // Variable Initialization
    lv_x = 300;
    lv_width = lv_x;
    // Actions""").replace("gv_dialog,300,30", "gv_dialog,lv_width,30")
def project(script):
    state = ScriptState()
    body = script.split("runActions){")[1].split("\n}")[0]
    worker = wait_worker("gt_show",body,1,script,staging={},staged_bindings=state.staged_bindings)[0]
    code, report = generate(script,(),(),expanded=True,transformed=worker,scripts=state)
    return worker,code,report

worker,code,report = project(priced)
assert claim in report and worker.count("uwHandoffText="+price)==1
assert "gv_prices[0]" not in code
assert 'StringToText(""), Color(100,100,100)' in code
audit(route_observers(worker)+"\n"+route_observers(code))
for edited in (priced.replace("gv_prices[0]", "GetPrice()"),
               priced.replace("gv_prices[0]", "gv_prices[Next()]"),
               priced.replace("Wait(0.0,c_timeGame);\n    gv_title", "Wait(1.0,c_timeGame);\n    gv_title")):
    assert claim not in project(edited)[2]
print("PASS snapshot caption handoff, constant local sizes and conservative rejection of side effects")
