"""Restore current panel placement across seat and handle changes."""
import quickjs
from ums_scenario.fields import generate, layout_recipes
from ums_scenario.templates import galaxy

source="""int gv_ui;
void Init(){
    DialogControlHookupStandard(c_triggerControlTypePanel,"UI/Body");
    gv_ui=DialogControlLastCreated();
    DialogControlSetPosition(gv_ui,PlayerGroupAll(),c_anchorTop,0,50);
}"""
seen=set()
assert layout_recipes(source,seen) and seen=={"gv_ui"}
for bad in (source.replace("Panel","Image"),source+"void X(){Other(gv_ui);}"):
    seen=set()
    layout_recipes(bad,seen)
    assert not seen
code,report=generate(source,(),(),expanded=True)
assert "StockPosition\tControl\tgv_ui" in report
assert code.index("UMSX_StockPosition47(gv_ui)") < code.index("UMSX_Control(k,gv_ui,true)")

import re
from pathlib import Path
assert code.index("UMSX_EndLayout();") < code.index("UMSX_CheckStock47(k,gv_ui)")
for args in ["DialogControlSetFullDialog(gv_ui,PlayerGroupAll(),true)",
             "DialogControlSetPositionRelative(gv_ui,PlayerGroupAll(),1,gv_other,2,3,4)"]:
    seen=set()
    assert layout_recipes(re.sub(r"DialogControlSetPosition\(.*\);",args+";",source),seen)
    assert seen=={"gv_ui"}

# Exercise the generated callback, including where verification is inserted.
from widget_vm48 import install
prepare = quickjs.Context()
start = code.index("bool UMSX_Prepare(")
install(prepare,code[start:code.index("\n}",start)+2])
prepare.eval("""
let calls=[],error="",failure="",gv_ui=42;
function step(name){calls.push(name);if(name===failure)error=name}
function UMSX_BeginLayout(){step("begin")}
function UMS_AutoPrepareFields(){step("prepare")}
function UMS_AutoRefresh(){step("refresh")}
function UMSX_EndLayout(){step("drain")}
function UMSX_CheckStock47(){step("readback")}
function DataTableGetString(_,k){if(k!=="UMS.VerifyError")throw Error(k);return error}
for(const [stop,expected] of [
 ["prepare","begin,prepare,drain"],
 ["refresh","begin,prepare,refresh,drain"],
 ["drain","begin,prepare,refresh,drain"],
 ["readback","begin,prepare,refresh,drain,readback"],
 ["","begin,prepare,refresh,drain,readback"]
]){
 failure=stop;calls=[];error="";
 if(UMSX_Prepare(false,true)!==(stop===""))throw Error("unexpected result "+stop);
 if(calls.join(",")!==expected || error!==stop)throw Error(stop+" "+calls);
}
""")
print("PASS generated UI restore always drains and skips refresh or readback after failure")

vm=quickjs.Context()
vm.eval("""
let c_maxPlayers=6,c_playerTypeUser=1,c_playerStatusActive=1,bag={},bank={},layout={};
let kind=6;
const c_triggerControlTypeCheckBox=4,UMSX_UIFlags=(id,p)=>layout[p].flags??15;
const c_triggerControlTypePanel=6, DialogControlGetType=()=>kind,UMSX_StandardControl=()=>kind===3;
const PlayerType=p=>1,PlayerStatus=p=>p==5?0:1,UMSX_LayoutKey=(id,p)=>id+"."+p;
const DataTableValueExists=(_,k)=>k in bag,DataTableSetString=(_,k,v)=>bag[k]=v;
const DataTableSetInt=DataTableSetString,DataTableSetBool=DataTableSetString,IntToString=String;
const DataTableGetString=(_,k)=>bag[k],DataTableGetInt=DataTableGetString,DataTableGetBool=DataTableGetString;
const UMS_LoadString=k=>bank[k]??"",UMS_LoadInt=k=>bank[k]??0,UMS_LoadBool=k=>bank[k];
const UMS_SaveInt=(k,v)=>bank[k]=v,UMS_SaveString=UMS_SaveInt;
const PlayerGroupSingle=p=>p,UMS_GetMappedPlayer=p=>5-p;
const StringWord=(s,n)=>s.split(" ")[n-1],StringToInt=Number;
const DialogControlGetWidth=(id,p)=>layout[p].w??0,DialogControlGetHeight=(id,p)=>layout[p].h??0;
const DialogControlGetRelativeControl=(id,p)=>layout[p].parent,DialogControlIsFullDialog=(id,p)=>layout[p].full;
const DialogControlGetRelativeAnchor=(id,p)=>layout[p].rel;
const DialogControlGetAnchor=(id,p)=>layout[p].a,DialogControlGetOffsetX=(id,p)=>layout[p].x,DialogControlGetOffsetY=(id,p)=>layout[p].y;
const UMSX_DialogControlSetFullDialog=(id,p,v)=>layout[p].full=v;
const UMSX_DialogControlSetPositionRelative=(id,p,a,parent,rel,x,y)=>Object.assign(layout[p],{a,parent,rel,x,y});
const UMSX_DialogControlSetPosition=(id,p,a,x,y)=>UMSX_DialogControlSetPositionRelative(id,p,a,0,0,x,y);
let uxUnknown=0,uxSkipped=0;
""")
from tracked_source import tracked_source
runtime=tracked_source()
parent=runtime.index("void UMSX_LayoutParent(")
install(vm,runtime[parent:runtime.index("\n}",parent)+2])
vm.eval("function DataTableValueRemove(_,k){delete bag[k]}")
layout=runtime[runtime.index("void UMSX_Layout("):runtime.index("int uxLayoutCount;")]
for body in (galaxy("StockPosition"),layout):
    body=re.sub(r"void (\w+)\(([^)]*)\)",lambda m:"function "+m[1]+"("+re.sub(r"\b(?:int|bool|string) ","",m[2])+")",body)
    vm.eval(re.sub(r"(?m)^    (?:int|bool|string|playergroup) ","    let ",body))
vm.eval("""
for(let i=0;i<100;i++){
    bag={"9.1":"stale","9.1P":101,"UMS.id.89":"panel"};bank={ALive:true};
    for(let p=1;p<5;p++) layout[p]={full:p==4,parent:p==3?89:0,rel:7,a:p,x:-i,y:0};
    UMSX_StockPosition47(9);
    if("9.5" in bag) throw Error("inactive seat");
    for(let p=1;p<5;p++){
        bank["Au"+p+"Type"]=7;
        UMSX_Layout("Au"+p,9,p,true);
        layout[p]={full:p!=1,parent:777,x:1000};
    }
    bag={"UMS.key.panel":117};
    for(let p=1;p<5;p++) UMSX_Layout("Au"+p,77,5-p,false);
    UMSX_CheckStock47("A",77);
    if(bag["UMS.VerifyError"] || layout[2].parent!==117 || layout[4].parent!==0 ||
       layout[4].x!==-i || layout[4].y!==0 || !layout[1].full || layout[2].rel!==7)
        throw Error(bag["UMS.VerifyError"]||"wrong placement");
    for(let [p,field,expected] of [[4,"x","offset X"],[2,"parent","parent"],[2,"rel","relative anchor"],[1,"full","stretch"]]){
        const original=layout[p][field];
        layout[p][field]=field=="full"?false:555;
        UMSX_CheckStock47("A",77);
        if(!bag["UMS.VerifyError"]?.endsWith(expected)) throw Error("missed "+expected);
        delete bag["UMS.VerifyError"];layout[p][field]=original;
    }
}
""")
print("PASS stock panel x100, stale journal, zero offsets, swapped players, stable parents, stretch and mismatch checks")

import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_stock_panels,tokens,pairs
from ums_scenario.verification.layout import verify_layout_transaction
def check_transaction(script):
    stream = list(tokens(script))
    return verify_layout_transaction(stream, pairs(stream))

callback = code[start:code.index("\n}",start)+2]
assert check_transaction(callback)
assert not check_transaction("void InitMap() {}")
for damaged in (
    callback.replace('return DataTableGetString(true,"UMS.VerifyError")=="";', "return true;"),
    callback.replace("UMSX_EndLayout();",""),
    callback.replace("UMSX_EndLayout();","UMSX_EndLayout(); UMSX_EndLayout();"),
    callback.replace("UMS.VerifyError","wrong",1),
    callback.replace("return false;", "return true;"),
    callback.replace("UMSX_EndLayout();", "UMSX_EndLayout(); UMS_AutoRefresh();"),
    callback.replace("UMSX_CheckStock47(", "UMS_AutoRefresh(); UMSX_CheckStock47("),
    'void Init(){TriggerCreate("UMSX_Prepare");}',
):
    assert damaged != callback
    try:
        check_transaction(damaged)
    except ValueError as exc:
        assert "UI" in str(exc)
    else:
        raise AssertionError("invalid layout transaction passed")
print("PASS packed callback rejects missing guards, reordered refresh and duplicate stages")

def audit(script):
    stream=list(tokens(script))
    assert verify_stock_panels(stream,pairs(stream),report.splitlines())==1
audit(code)
for edit in ("UMSX_EndLayout();","UMSX_CheckStock47(k,gv_ui);","UMSX_Control(k,gv_ui,true);",
             "UMSX_StockPosition47(gv_ui);"):
    try: audit(code.replace(edit,""))
    except ValueError: continue
    raise AssertionError(edit)
print("PASS packed panel placement rejects missing sampling, write, drain and readback")

array=source.replace("int gv_ui;", "int[2] gv_ui;").replace("gv_ui=", "gv_ui[1]=").replace("(gv_ui,","(gv_ui[1],")
code,report=generate(array,(),(),expanded=True)
audit(code)
try: audit(code.replace('IntToString(i0);','IntToString(0);'))
except ValueError: pass
else: raise AssertionError("packed panel key used a constant index")

vm.eval("""
kind=3;
for(let i=0;i<100;i++){
    bank=i%3===0?{ARaw48:5}:i%3===1?{AChild:2}:{ASlot47:2,AUILive:true};bag={"9.1":"old","9.1P":777,"UMS.ui.9.1W":991};
    for(let p=1;p<5;p++) layout[p]={full:false,parent:0,a:p,x:p==1?100000:i-50,y:0,w:i+p,h:0};
    UMSX_StockPosition47(9);
    for(let p=1;p<5;p++){
        bank.ASeats48=31;
        bank["Au"+p+"Flags"]=15;
        bank["Au"+p+"Type"]=4;
        bank["Au"+p+"HasW"]=true;
        bank["Au"+p+"W"]=bag["UMS.ui.9."+p+"W"];
        bank["Au"+p+"H"]=bag["UMS.ui.9."+p+"H"];
        UMSX_Layout("Au"+p,9,p,true);
        layout[p]={full:false,parent:0,a:7,x:99,y:88};
    }
    bag={};
    for(let p=1;p<5;p++){
        UMSX_Layout("Au"+p,88,5-p,false);
        layout[5-p].w=bank["Au"+p+"W"];
    }
    if(layout[4].w!==i+1) throw Error("stale size");
    UMSX_CheckStock47("A",88);
    if(bag["UMS.VerifyError"] || layout[4].x!==100000 || layout[1].x!==i-50 || layout[4].y!==0)
        throw Error("wrong staged placement");
    for (const [field,expected] of [["w","size"],["x","offset X"],["flags","enabled"]]){
        const old=layout[4][field];
        layout[4][field]=field==="flags"?11:old+1;
        UMSX_CheckStock47("A",88);
        if(!bag["UMS.VerifyError"]?.includes(expected))throw Error("missed "+field+" drift");
        delete bag["UMS.VerifyError"];layout[4][field]=old;
    }
    layout[4].h=1;
    UMSX_CheckStock47("A",88);
    if(!bag["UMS.VerifyError"]?.endsWith("size"))throw Error("missed size drift");
    delete bag["UMS.VerifyError"];layout[4].h=0;
    layout[4].y=1;
    UMSX_CheckStock47("A",88);
    if(!bag["UMS.VerifyError"]?.endsWith("offset Y"))throw Error("missed offset");
}
""")
print("PASS native, staged and owned control placement x100, player-specific offscreen and zero offsets, fresh IDs and drift")

register=runtime[runtime.index("void UMSX_Key("):runtime.index("void UMSX_Layout(")]
register=register.replace("void UMSX_Key(string key,int oldId,int newId)","function UMSX_Key(key,oldId,newId)")
vm.eval(re.sub(r"(?m)^    (?:int|string) ","    let ",register))
vm.eval("""
function DataTableValueRemove(_,k){delete bag[k]}
for(let i=0;i<100;i++){
    const order=i%2?["A","B"]:["B","A"];
    bag={};bank=i%2?{ARaw48:5}:{ASlot47:2,AUILive:true};
    for(let k of order)UMSX_Key(k,0,k==="A"?9:89);
    for(let p=1;p<5;p++)layout[p]={full:false,parent:89,rel:7,a:2,x:i,y:-2};
    UMSX_StockPosition47(9);
    for(let p=1;p<5;p++){
        bank.ASeats48=31;
        bank["Au"+p+"Flags"]=15;
        bank["Au"+p+"Type"]=4;
        bank["Au"+p+"HasW"]=true;
        bank["Au"+p+"W"]=bag["UMS.ui.9."+p+"W"];
        bank["Au"+p+"H"]=bag["UMS.ui.9."+p+"H"];
        UMSX_Layout("Au"+p,9,p,true);
        layout[p]={full:false,parent:13,rel:0,a:5,x:-2,y:7};
    }
    for(let k of order.slice().reverse())UMSX_Key(k,0,k==="A"?89:209);
    if("UMS.id.9" in bag||bag["UMS.id.89"]!=="A")throw Error("stale alias");
    for(let p=1;p<5;p++)UMSX_Layout("Au"+p,89,5-p,false);
    UMSX_CheckStock47("A",89);
    if(bag["UMS.VerifyError"]||layout[2].parent!==209||layout[2].x!==i)throw Error("anchor drift");
    UMSX_Key("B",0,0);
    if("UMS.id.209" in bag||"UMS.key.B" in bag)throw Error("retired anchor");
}
""")
print("PASS relative anchor with both registration orders and reused child ID x100")

# A native lookup may still return the old number. Sampling must not
# overwrite the child's previous stamp without an observed new placement.
vm.eval("""
bag={};bank={};
layout[1]={full:false,parent:81,rel:0,a:4,x:0,y:0};
UMSX_Key("original",0,81);
UMSX_StockPosition47(9);
delete bag["UMS.anchor.81"];
UMSX_Key("original",81,0);
UMSX_Key("replacement",0,81);
UMSX_LayoutParent("sibling",81);
UMSX_StockPosition47(9);
UMSX_Layout("stale",9,1,true);
if(bank.stalerel || !bag["UMS.Block"]?.includes("anchor")) throw Error("reused parent accepted");
delete bag["UMS.Block"];
UMSX_LayoutParent("9.1",81);
UMSX_StockPosition47(9);
UMSX_Layout("fresh",9,1,true);
if(bank.freshrel!=="replacement" || bag["UMS.Block"]) throw Error("fresh parent lost");
""")
print("PASS stock sampling preserves generation evidence until explicit reattachment")

vm.eval("""
for (const [marker,id,issue] of [[5,0,"presence"],[1,89,"presence"],[6,89,"type"]]){
    bank={ARaw48:marker};bag={};
    UMSX_CheckStock47("A",id);
    if(!bag["UMS.VerifyError"]?.includes(issue)) throw Error("ignored raw "+issue);
}
""")
print("PASS native control verification catches missing, future and changed type after refresh")
