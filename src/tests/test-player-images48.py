from ums_scenario.fields import generate
from ums_scenario.waits import wait_worker
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.compiler.player_images import emit
from ums_scenario.presentation import binding_key
import quickjs
import re

source="""int[13] gv_windows;
int[13] gv_badges;
trigger gt_open;
bool gt_open_Func(bool testConds,bool runActions){
    // Automatic Variable Declarations
    playergroup group;
    int seat;
    // Actions
    if (!runActions) {return true;}
    group = PlayerGroupActive();
    seat = -1;
    while (true) {
        seat = PlayerGroupNextPlayer(group, seat);
        if (seat < 0) { break; }
        Wait(1.0, c_timeGame);
        DialogCreate(300,100,c_anchorCenter,0,-12,true);
        Wait(0.0, c_timeGame);
        gv_windows[seat] = DialogLastCreated();
        DialogControlCreate(gv_windows[seat], c_triggerControlTypeImage);
        Wait(0.0, c_timeGame);
        gv_badges[seat] = DialogControlLastCreated();
        Wait(0.0, c_timeGame);
        DialogControlSetSize(gv_badges[seat], PlayerGroupAll(), 300, 100);
        DialogSetImageVisible(gv_windows[seat], false);
        DialogSetVisible(gv_windows[seat], PlayerGroupAll(), true);
    }
    return true;
}
void gt_open_Init(){
    gt_open=TriggerCreate("gt_open_Func");
    TriggerAddEventMapInit(gt_open);
}
void InitTriggers(){gt_open_Init();}
void InitMap(){InitTriggers();}
"""

def build(text, drop=False):
    state=ScriptState()
    worker=wait_worker("gt_open",text.split("runActions){")[1].split("\n}")[0],1,text,
                       staging={},staged_bindings=state.staged_bindings)[0]
    if drop:
        state.staged_bindings.clear()
    return generate(text,(),(),expanded=True,transformed=worker,scripts=state)
blend=source.replace("DialogControlSetSize(", """libNtve_gf_SetDialogItemBlendMode(gv_badges[seat], c_triggerBlendModeAdd, PlayerGroupAll());
        Wait(0.0, c_timeGame);
        DialogControlSetSize(""")
assert "PlayerImage\t" in build(blend)[1]
for bad in (blend.replace("c_triggerBlendModeAdd","Compute()"),
            blend.replace("c_triggerBlendModeAdd, PlayerGroupAll()", "c_triggerBlendModeAdd, Compute()"),
            "int c_triggerBlendModeAdd;"+blend):
    assert "PlayerImage\t" not in build(bad)[1]
code,report=build(source)
assert "PlayerImage\tgv_windows[i0]\tgv_badges[i0]" in report
assert "Supported\tControl\tgv_badges[i0]" in report
assert "Supported\tDialog\tgv_windows[i0]" in report
assert "Estimated\tControl.Fade" not in report
outside = source+"void F(){DialogControlFadeTransparency(gv_badges[2],PlayerGroupAll(),1.0,0.5);}"
assert "Estimated\tControl.Fade\tgv_badges[i0]" in build(outside)[1]
assert "PlayerImage\t" not in build(outside.replace(",1.0,0.5",",1.0"))[1]
lost_frame = build(source,True)[1]
assert "PlayerImage\t" not in lost_frame
assert "Supported\tControl\tgv_badges[i0]" not in lost_frame
for bad in [
    source+"void Use(){Pass(gv_badges[3]);}",
    source+"void Use(){gv_windows[2]=0;}",
    source+"void Use(){DialogDestroyAll();}",
    source.replace("gv_badges[seat] =", "gv_badges[1] ="),
    source.replace("PlayerGroupAll(), 300", "PlayerGroupAll(), Compute()"),
    source.replace("int[13] gv_badges;", "int[10] gv_badges;"),
    source.replace("c_triggerControlTypeImage","c_triggerControlTypeButton"),
]:
    assert "PlayerImage\t" not in build(bad)[1]
print("PASS player image ownership requires exact dimensions, typed handoffs, isolated writes and literal arguments")

pairs={"gv_windows[i0]":("gv_badges[i0]",("300","100","c_anchorCenter","0","-12","true"))}
save,prepare=[emit(pairs,"gv_windows[i0]",flag) for flag in (True,False)]
assert code.count(save)==1 and code.count(prepare)==1
control=binding_key("gv_badges[i0]","Control")
panel=binding_key("gv_windows[i0]","Dialog")
assert "UMS_LoadInt(k+\"Stage48\")>3" in code
assert "UMSX_Control(k,gv_badges[i0],false)" not in code
vm=quickjs.Context()
vm.set("child",control)
vm.set("parent",panel)
vm.eval("""
const IntToString=String;
let i0=0,k,seq=20,issue,bank={},parents={},objects={},calls=0;
let gv_badges=Array(13).fill(-1),gv_windows=Array(13).fill(-1);
let c_anchorCenter=5,c_triggerControlTypeImage=2,c_invalidDialogControlId=-1,c_invalidDialogId=-1;
function UMS_SaveInt(key,v){bank[key]=v;}
function UMS_LoadInt(key){return bank[key]||0;}
function DialogCreate(w,h,a,x,y,b){if(w!==300||h!==100||y!==-12)throw Error('geometry');objects[++seq]=true;return seq;}
function UMSX_DialogControlCreate(panel,type){if(!objects[panel]||type!==2)throw Error('owner');parents[++seq]=panel;return seq;}
function DialogControlGetDialog(id){return parents[id];}
function DialogControlGetType(id){if(!parents[id])throw Error('dead id');return 2;}
function UMS_RegisterControl(key,id){if(key!==child+'_'+i0||id!==0)throw Error('child register');}
function UMS_RegisterDialog(key,id){if(key!==k||id!==0)throw Error('window register');}
function UMSL47_ForgetControl(id){if(!parents[id])throw Error('unknown child');}
function DialogControlDestroy(id){delete parents[id];}
function UMSX_DialogDestroy(id){if(Object.values(parents).includes(id))throw Error('destroy order');delete objects[id];}
function UMSX_Control(key,id,writing){if(key!==child+'_'+i0||id!==gv_badges[i0]||writing)throw Error('restore');calls++;}
function UMSX_CheckStartupImage47(key,id){if(parents[id]!==gv_windows[i0])throw Error('wrong parent');}
function DataTableSetString(_,key,v){issue=key;}
function save(){"""+save+"""}
function prepare(){"""+prepare+"""}
for(let n=0;n<100;n++){
    let stages=[];
    for(i0=0;i0<13;i0++){
        k=parent+'_'+i0;
        stages[i0]=1+(n+i0)%3;
        bank[k+'Stage48']=stages[i0];
        prepare();
        save();
        if(issue||bank[k+'Stage48']!==stages[i0])throw Error('capture');
    }
    if(n%2===0){objects={};parents={};gv_windows.fill(-1);gv_badges.fill(-1);}
    for(i0=12;i0>=0;i0--){
        k=parent+'_'+i0;
        if(n%2){bank[k+'Stage48']=1+stages[i0]%3;prepare();}
        bank[k+'Stage48']=stages[i0];
        prepare();
        let checkpoint=seq;
        prepare();
        if(seq!==checkpoint||issue||(gv_windows[i0]>0)!==(stages[i0]>1)||
           (gv_badges[i0]>0)!==(stages[i0]===3))throw Error('stage');
    }
}
i0=2;k=parent+'_2';bank[k+'Stage48']=3;prepare();
let old=gv_badges[i0];parents[old]=99999;bank[k+'Stage48']=1;prepare();
if(issue!=='UMS.VerifyError'||parents[old]!==99999||gv_badges[i0]!==old)throw Error('foreign');
issue='';save();if(issue!=='UMS.Block')throw Error('foreign save');
""")
print("PASS 100 player-image cycles across 13 slots, mid-construction, new sessions, repeated restore and foreign child")

import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_player_images import verify_player_images
from ums_scenario.parser.lexer import tokens,pairs as token_pairs
from ums_scenario.analysis.actions import route_observers

worker=wait_worker("gt_open",source.split("runActions){")[1].split("\n}")[0],1,source,
                   staging={},staged_bindings={})[0]
packed=route_observers(worker)+"\n"+route_observers(code)

def audit(script):
    stream=list(tokens(script))
    return verify_player_images(stream,token_pairs(stream),report.splitlines())

assert audit(packed)==1
indexed=packed.replace("DataTableSetString(true,error,", "DataTableSetString(true,UMSX_TableKey(error),")
assert indexed!=packed and audit(indexed)==1
for bad in (indexed.replace("UMSX_TableKey(error)", "UMSX_TableKey(other)", 1),
            indexed.replace("UMSX_TableKey(error)", "error", 1)):
    try:
        audit(bad)
    except ValueError as exc:
        assert "panel validation" in str(exc)
    else:
        raise AssertionError("altered error routing accepted")
for before,after in [("UMSF48_PlayerPanel(k,true,gv_windows[i0],true)","UMSF48_PlayerPanel(k,true,gv_windows[0],true)"),
                     ("UMS_RegisterDialog(k,gv_windows[i0]);","UMS_RegisterDialog(k,gv_windows[0]);"),
                     ('actual!=expected','false'),
                     ('cursor=UMS_LoadInt(key+"int1")','cursor=UMS_LoadInt(key+"int2")'),
                     ('if (step<=2)', 'if (step<=1)'),
                     ('if (!UMSF48_PlayerFrames())','if (false)'),
                     ("gv_badges[seat]=uwHandoffNew","gv_badges[2]=uwHandoffNew"),
                     ("gv_windows[i0]=DialogCreate(300","gv_windows[i0]=DialogCreate(301"),
                     ('UMS_LoadInt(k+"Stage48")>3','UMS_LoadInt(k+"Stage48")>4'),
                     ('UMSX_Control(k,gv_badges[i0],true);',''),
                     ('UMS_SaveInt(k+"Stage48",2);','')]:
    assert before in packed
    try:
        audit(packed.replace(before,after))
    except ValueError as exc:
        assert "player image" in str(exc), exc
    else:
        raise AssertionError(before)
print("PASS packed player worker, geometry, presence, preflight and properties")

from ums_scenario.compiler.frames import frame_io
from check_player_loops import exercise

plans={}
handler=wait_worker("gt_open",source.split("runActions){")[1].split("\n}")[0],1,source,staging=plans)
runtime=frame_io({1:("gt_open",*handler)},0,staging=plans)
script=route_observers(runtime)+"\n"+route_observers(code)
counts=exercise(script,report.splitlines())
assert counts=={"families":1,"checkpoints":12,"resumes":48},counts
for before,after in [("uwDataint1[i]=UMS_LoadInt(k);","uwDataint1[i]=0;"),
                     ("gv_windows[uwDataint1[i]],","gv_windows[0],")]:
    assert before in script
    try:
        exercise(script.replace(before,after),report.splitlines())
    except ValueError as exc:
        assert "failed" in str(exc),exc
    else:
        raise AssertionError(before)
print("PASS all generated wait frames through the field codec, stale cursor and pending child detected")

# In a fresh session the window is newly created. Suppressing restoration
# of the background must break the continuous-run comparison.
from unittest.mock import patch
original_read = Path.read_text
def damaged_codec(path, *args, **kwargs):
    text = original_read(path, *args, **kwargs)
    if path.name == "Presentation.galaxy":
        setter = "DialogSetImageVisible(id,ums_i(s,9)==1);"
        assert setter in text
        return text.replace(setter,"")
    return text

with patch.object(Path, "read_text", damaged_codec):
    try:
        exercise(script, report.splitlines())
    except ValueError as exc:
        assert "Dialog image visible mismatch" in str(exc), exc
    else:
        raise AssertionError("Lost window background was not detected")
print("PASS actual window codec detects a skipped background restore in a fresh session")

def damaged_size(path, *args, **kwargs):
    text = original_read(path, *args, **kwargs)
    if path.name=="TechnologyAndScenes.galaxy":
        setter='UMSX_DialogControlSetSize(id,pg,UMS_LoadInt(k+"W"),UMS_LoadInt(k+"H"));'
        assert setter in text
        return text.replace(setter,"")
    return text

with patch.object(Path, "read_text", damaged_size):
    try:
        exercise(script, report.splitlines())
    except ValueError as exc:
        assert "size" in str(exc).lower(), exc
    else:
        raise AssertionError("Lost control size was not detected")
print("PASS actual image codec detects a skipped size restore")

def damaged_curtain(path, *args, **kwargs):
    text = original_read(path, *args, **kwargs)
    if path.name=="DialogControls.galaxy":
        setter="libA55E0401_gf_GuiOverlaySeat(slot,p,visible);"
        assert setter in text
        return text.replace(setter,"libA55E0401_gf_GuiOverlaySeat(slot,p,false);")
    return text

with patch.object(Path, "read_text", damaged_curtain):
    try:
        exercise(script, report.splitlines())
    except ValueError as exc:
        assert "Player window visibility mismatch" in str(exc), exc
    else:
        raise AssertionError("Wrong deferred visibility mask was not detected")
print("PASS player visibility remains hidden under the curtain and rejects lost deferred seats")

frame=code.split("bool UMSF48_PlayerFrames() {")[1].split("\n}")[0]
vm=quickjs.Context()
vm.set("panel",panel)
vm.eval("""
let bank={},error="";
const IntToString=String;
function UMS_LoadInt(key){return bank[key]||0;}
function UMS_LoadBool(key){return bank['B'+key]||false;}
function DataTableSetString(_,k,msg){error=msg;}
function validate(){"""+re.sub(r"\b(?:int|string|bool) ","let ",frame)+"""}
function check(expected){
    error="";
    if(validate()!==expected || !!error===expected)throw Error('wrong validation '+error);
}
const key='UW18_1_';
bank.UW18Count=1;
bank[key+'owner']=1;
bank[key+'playergroup1']=10;
bank['B'+key+'playergroup1']=true;
for(let p=0;p<13;p++)bank[panel+'_'+p+'Stage48']=1;
for(let seat of [1,3]){
    bank[key+'int1']=seat;
    for(let pc=1;pc<=4;pc++){
        bank[key+'step']=pc;
        let slot=panel+'_'+seat+'Stage48';
        bank[slot]=pc<=2?1:pc===3?2:3;
        check(true);
        for(let [k,v] of [[key+'int1',0],[key+'int1',2],[key+'int1',13],
            [key+'step',0],[key+'playergroup1',8192|10],[key+'playergroup1',0],['B'+key+'playergroup1',false],[slot,0],
            [panel+'_2Stage48',3],['UW18Count',999999]]){
            let saved=bank[k];bank[k]=v;check(false);bank[k]=saved;
        }
    }
}
for(const name of Object.keys(bank)){
    if(name.includes(key))bank[name.replace(key,'UW18_2_')]=bank[name];
}
bank.UW18Count=2;check(false);
bank[key+'owner']=2;bank[key+'int1']=0;check(true);
""")
print("PASS player frame preflight checks sparse groups, cursor, every phase, foreign fields and count bounds")

roster=code.split("bool UMSF48_PlayerImageRoster(string key,bool present) {")[1].split("\n}")[0]
vm.eval("""
const c_maxPlayers=16,c_triggerControlTypeImage=2;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
function UMSX_BankKeyExists(src,section,key){return key in bank;}
Object.assign(bank,{slotu3Flags:10,Bslotu3HasW:true,Bslotu3HasImage:true,Islotu3W:0,Islotu3H:0,Sslotu3Image:""});
function validateRoster(key,present){"""+re.sub(r"\b(?:int|string) ","let ",roster)+"""}
function expectRoster(mask,type,present,expected){
    error="";
    bank.slotSeats48=mask;
    bank.slotu3Type=type;
    if(validateRoster("slot",present)!==expected || !!error===expected)throw Error('wrong roster '+error);
}
expectRoster(0,0,false,true);
expectRoster(0,0,true,false);
expectRoster(1,0,true,true);
expectRoster(9,3,true,true);
for(const value of [0,2,8,26,-1]){
    bank.slotu3Flags=value;
    expectRoster(9,3,true,false);
}
bank.slotu3Flags=15;
expectRoster(9,3,true,true);
expectRoster(9,3,false,false);
expectRoster(8,3,true,false);
expectRoster(9,0,true,false);
expectRoster(9,4,true,false);
expectRoster(1,3,true,false);
expectRoster(65545,3,true,false);
""")
print("PASS player image roster presence, high bits, missing seat, stale seat and wrong control kind")

resize = source + """
fixed[13] scales;
void Resize(int i) {
    DialogSetSize(gv_windows[i],FixedToInt(scales[i]),56);
    DialogSetSize(gv_windows[i],0,56);
}
"""
resized,review=build(resize)
assert "Supported\tDialog\tgv_windows[i0]" in review and "DialogSetSize" in review
assert "Supported\tControl\tgv_badges[i0]" in review
assert "PlayerImage\t" not in build(resize.replace("FixedToInt(scales[i])","Foreign()"))[1]
print("PASS external dimension inputs and zero width, opaque resize rejected")

from widget_vm48 import install
from ums_scenario.templates import galaxy
sizes=quickjs.Context()
install(sizes,galaxy("PlayerPanel"))
sizes.eval("""
let row="",width,height,err="";
const c_maxPlayers=3,c_playerTypeUser=1,c_playerStatusActive=1;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
const StringWord=(row,i)=>row.split(" ")[i-1]||"",IntToString=String,StringToInt=v=>parseInt(v)||0;
const libA55E0401_gf_GuiGet=k=>k.startsWith("layout")?"0 absolute":row;
function DataTableSetString(_,k,v){err=k}
const UMS_LoadInt=()=>3,UMSX_BankKeyExists=()=>true, DialogIsModal=()=>true;
const DialogIsFullscreen=()=>false,DialogGetRelativeDialog=()=>0,DialogIsEnabled=()=>true;
const DialogIsImageVisible=()=>false,DialogGetWidth=()=>width,DialogGetHeight=()=>height;
const DialogGetAnchor=()=>1,DialogGetOffsetX=()=>12,DialogGetOffsetY=()=>8;
const UMSX_OverlayIndex=()=>0,UMS_GetMappedPlayer=p=>3-p,PlayerType=()=>1,PlayerStatus=()=>1;
const UMSX_WindowVisibility=(id,overlay,q)=>q===2;
for(let i=0;i<100;i++){
    width=i%2?0:i*2; height=56;
    row="2 1 "+width+" "+height+" 1 12 8 0 0 0 0 0 0 1";
    if(!UMSF48_PlayerPanel("a",true,1,true)) throw Error(err);
    width++;
    if(UMSF48_PlayerPanel("a",true,1,true)) throw Error("wrong width");
    width--;
    height++;
    if(UMSF48_PlayerPanel("a",true,1,true)) throw Error("wrong height");
    row=row.replace(" 56 "," invalid ");
    if(UMSF48_PlayerPanel("a",true,1,false)) throw Error("bad height");
}
""")
print("PASS player panel preflight and native readback x100, zero widths and swapped seats")

delayed = resize.replace("group = PlayerGroupActive();","Wait(0.6,c_timeGame);group = PlayerGroupActive();")
delayed = delayed.replace("FixedToInt(scales[i])","FixedToInt(scales[UnitGetOwner(EventUnit())])")
delayed_code,delayed_report = build(delayed)
assert "PlayerImage\t" in delayed_report
assert "PlayerImage\t" not in build(delayed.replace("EventUnit()","Other()"))[1]
assert "PlayerImage\t" not in build(delayed.replace("EventUnit()","EventUnit(i)"))[1]
worker=wait_worker("gt_open",delayed.split("runActions){")[1].split("\n}")[0],1,delayed,
                   staging={},staged_bindings={})[0]
stream=list(tokens(route_observers(worker)+"\n"+route_observers(delayed_code)))
assert verify_player_images(stream,token_pairs(stream),delayed_report.splitlines())==1
early=delayed_code.split("bool UMSF48_PlayerFrames() {")[1].split("\n}")[0]
vm=quickjs.Context()
vm.set("panel",panel)
vm.eval("""
let bank={},error="";
const IntToString=String;
function UMS_LoadInt(key){return bank[key]||0;}
function UMS_LoadBool(key){return bank['B'+key]||false;}
function DataTableSetString(_,k,msg){error=msg;}
function validate(){"""+re.sub(r"\b(?:int|string|bool) ","let ",early)+"""}
const key='UW18_1_';
bank.UW18Count=1;
bank[key+'owner']=1;
bank[key+'step']=1;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
const UMSX_BankKeyExists=(_,s,k)=>(k[0]==="I"?k.slice(1):k) in bank;
for(let p=0;p<13;p++)bank[panel+'_'+p+'Stage48']=1;
if(validate())throw Error("missing pre-loop keys");
bank[key+'int1']=0;
bank[key+'playergroup1']=0;
bank['B'+key+'playergroup1']=false;
if(!validate())throw Error(error);
for(const field of [key+'int1',key+'playergroup1','B'+key+'playergroup1',panel+'_2Stage48']){
    let old=bank[field];bank[field]=2;
    if(validate())throw Error("accepted bad early field "+field);
    bank[field]=old;
}
bank[key+'step']=2;
if(validate())throw Error("empty loop cursor");
bank[key+'int1']=1;
bank[key+'playergroup1']=2;
bank['B'+key+'playergroup1']=true;
if(!validate())throw Error("first player handoff "+error);
""")
print("PASS delayed startup before group creation, first seat handoff and packed proof")
