"""NativeLib constructor arguments must survive a later move and resize."""
from pathlib import Path
import re
import quickjs
from ums_scenario.frontend.recovery_ast import verify_worker

from ums_scenario.templates import galaxy
from tracked_source import tracked_source
source = galaxy('ForgetControl').replace('UMSL47_ForgetControl','ums_resetControl')+'\n'+tracked_source()
def function(name):
    body = re.search(r"^\w+ "+name+r"\(.*?^}",source,re.S|re.M)[0]
    verify_worker(body)
    body = re.sub(r"^\w+ (\w+)\(",r"function \1(",body)
    body = re.sub(r"^    (?:int|string|playergroup|bool|fixed) ","    let ",body,flags=re.M)
    return re.sub(r"\b(?:int|bool|text|color|fixed|string|playergroup) (?=\w+[,)])","",body)

names=["ums_resetControl","UMSX_LayoutKey","UMSX_InitialLayout","UMSX_Layout","UMSX_State"]
names += ["UMSX_libNtve_gf_CreateDialogItem"+kind for kind in ("Button","Label","Image")]
vm=quickjs.Context()
vm.eval("""
let table=new Map(),bank=new Map(),writes=[],made=0,next=7,uxUnknown=0;
const c_maxPlayers=5,c_playerTypeUser=1,c_playerStatusActive=1;
const c_triggerControlPropertyTextWriteout=28,c_triggerControlPropertyTextWriteoutDuration=29;
const c_triggerControlPropertyText=1,c_triggerControlPropertyTooltip=2,
      c_triggerControlPropertyHoverImage=3,c_triggerControlPropertyImageType=4,
      c_triggerControlPropertyTiled=5,c_triggerControlPropertyBlendMode=6;
const PlayerType=p=>p===4?0:1,PlayerStatus=p=>p===2?0:1;
const IntToString=String,StringToInt=Number,StringWord=(s,n)=>s.split(" ")[n-1];
function ColorWithAlpha(...args){return args.join(",")}
function PlayerGroupAll(){return "all"}
function PlayerGroupSingle(p){return p}
function create(){made++;return next}
const libNtve_gf_CreateDialogItemButton=create,libNtve_gf_CreateDialogItemLabel=create,
      libNtve_gf_CreateDialogItemImage=create;
function DataTableValueRemove(_,k){table.delete(k)}
function store(_,k,v){table.set(k,v)}
const DataTableSetInt=store,DataTableSetColor=store,DataTableSetString=store;
const DataTableValueExists=(_,k)=>table.has(k),DataTableGetInt=(_,k)=>table.get(k),
      DataTableGetString=(_,k)=>table.get(k);
function remember(...args){writes.push(args)}
const UMSX_ObserveInt=remember,UMSX_ObserveBool=remember,UMSX_ObserveString=remember,
      UMSX_RememberImage=remember,UMSX_RememberText=remember;
function UMSX_Appearance(){}
function UMSX_UIFlags(){return 15}
function UMSX_ApplyFlags(){}
const UMS_SaveInt=(k,v)=>bank.set(k,v),UMS_SaveBool=UMS_SaveInt,UMS_SaveString=UMS_SaveInt;
const UMS_LoadInt=k=>bank.get(k)||0,UMS_LoadBool=UMS_LoadInt,UMS_LoadString=k=>bank.get(k)||"";
const UMSX_DialogControlSetPosition=remember,UMSX_DialogControlSetSize=remember;
const UMSX_StandardControl=id=>!table.has("UMS.xml."+id),UMSX_DialogControlSetFullDialog=remember;
"""+"\n".join(function(n) for n in names)+"""
for(let i=0;i<100;i++){
    bank.clear();table.clear();writes=[];made=0;
    next=7;
    for(const id of [7,8,9]){
        table.set('UMS.xml.'+id,'obsolete');
        table.set('UMS.ui.'+id+'.1Gray',true);
    }
    const transparent=ColorWithAlpha(0,0,0,0);
    UMSX_libNtve_gf_CreateDialogItemButton(10,0,41,2,-3,14,"","buy","hover");
    next=8;
    UMSX_libNtve_gf_CreateDialogItemImage(10,32,0,5,0,-8,"help","image",7,false,transparent,4);
    next=9;
    UMSX_libNtve_gf_CreateDialogItemLabel(10,16,11,3,7,-4,"label",transparent,false,0);
    for(const id of [7,8,9]){
        if(table.get("UMS.ctor."+id)!==2)throw Error("missing NativeLib origin");
        if(table.has('UMS.xml.'+id)||table.has('UMS.ui.'+id+'.1Gray'))throw Error("stale "+id);
    }
    if(made!==3 || table.has("UMS.ui.9.1C") || table.get("UMS.ui.8.3C")!==transparent)
        throw Error("wrong initial color");
    if(table.has("UMS.ui.7.2W") || table.has("UMS.ui.7.4W"))throw Error("wrong audience");
    for(let expected of [[7,3,"all","hover"],[8,2,"all","help"],[8,4,"all",7],
                         [9,28,"all",false],[8,5,"all",false],[8,6,"all",4]]){
        if(!writes.some(x=>JSON.stringify(x)===JSON.stringify(expected)))throw Error("missing "+expected);
    }
    const size=table.size,count=writes.length;
    next=0;
    UMSX_libNtve_gf_CreateDialogItemImage(0,0,0,0,0,0,"","",0,false,transparent,0);
    if(table.size!==size || writes.length!==count) throw Error("invalid id was recorded");
    for(let [id,w,h,a,x,y] of [[7,0,41,2,-3,14],[8,32,0,5,0,-8],[9,16,11,3,7,-4]]){
        UMSX_State("k",id,1,1,true);
        table.set("UMS.ui."+id+".1W",555);
        table.set("UMS.pos."+id+".1","1 0 90 91");
        writes=[];
        UMSX_State("k",id+100,3,3,false);
        UMSX_Layout("k",id+100,3,false);
        if(bank.get("kfull")!==1)throw Error("missing default stretch");
        if(JSON.stringify(writes)!==JSON.stringify([[id+100,3,w,h],[id+100,3,false],[id+100,3,a,x,y]]))
            throw Error("future geometry survived "+JSON.stringify(writes));
    }
}
""")
print("PASS NativeLib geometry x100, remap, image properties, transparent label sentinel and failed constructor")

vm=quickjs.Context()
names=["ums_resetControl","UMSX_LayoutKey","UMSX_InitialLayout","UMSX_ObserveBool",
       "UMSX_libNtve_gf_CreateDialogItemCheckBox","UMSX_Mismatch","UMSX_Properties"]
vm.eval("""
let table=new Map(),bank=new Map(),live=new Map(),reads=new Map(),standard=true;
const BoolToInt=Number,DataTableGetString=(_,k)=>table.get(k)??"";
const c_maxPlayers=4,c_playerTypeUser=1,c_playerStatusActive=1;
const c_triggerControlPropertyTextWriteout=28;
const c_triggerControlPropertyChecked=1,c_triggerControlPropertyTooltip=2,
      c_triggerControlPropertyTiled=3,c_triggerControlPropertyClickOnDown=4,
      c_triggerControlPropertyBackgroundVisible=5,c_triggerControlPropertyAcceptMouseTarget=6,
      c_triggerControlTypeCheckBox=7,c_triggerControlTypeEditBox=8,c_triggerControlTypeSlider=101,c_triggerControlTypeProgressBar=102;
const PlayerType=p=>1,PlayerStatus=p=>1,PlayerGroupAll=()=>[1,2,3],PlayerGroupHasPlayer=(g,p)=>g.includes(p);
const IntToString=String,ColorWithAlpha=(...v)=>v.join(",");
function DataTableValueExists(_,k){return table.has(k)}
function DataTableValueRemove(_,k){table.delete(k)}
function store(_,k,v){table.set(k,v)}
const DataTableSetInt=store,DataTableSetString=store,DataTableSetBool=store;
const DataTableGetInt=(_,k)=>table.get(k),DataTableGetBool=DataTableGetInt;
const UMS_SaveInt=(k,v)=>bank.set(k,v),UMS_SaveBool=UMS_SaveInt;
const UMS_LoadInt=k=>bank.get(k)||0,UMS_LoadBool=k=>bank.get(k);
function UMSX_RememberText(id,prop,g,v){table.set("tip",v)}
function UMSX_StandardControl(id){return standard}
function DialogControlGetType(id){return c_triggerControlTypeCheckBox}
function libNtve_gf_CreateDialogItemCheckBox(panel,w,h,a,x,y,tip,value){
    for(let p=1;p<4;p++)live.set(p,value);
    return 17;
}
function DialogControlGetPropertyAsBool(id,prop,p){
    if(!standard || ![17,18].includes(id) || prop!==1)throw Error("unavailable getter");
    const key=id+":"+p;
    reads.set(key,(reads.get(key)??0)+1);
    return live.get(p);
}
function UMSX_DialogControlSetPropertyAsBool(id,prop,g,value){
    if(id!==18 || prop!==1)throw Error("bad target");
    for(let p of g)live.set(p,value);
}
"""+"\n".join(function(n) for n in names)+"""
for(let i=0;i<100;i++){
    table.clear();bank.clear();standard=true;
    const initial=i%2===0;
    table.set('UMS.ui.17.1Gray',true);
    UMSX_libNtve_gf_CreateDialogItemCheckBox(10,31,42,1,-1,0,"help",initial);
    if(table.has('UMS.ui.17.1Gray'))throw Error("stale checkbox");
    if(table.get("tip")!=="help" || table.get("UMS.ui.17.1W")!==31)throw Error("missing constructor state");
    live.set(1,!initial);
    UMSX_Properties("a","UMS.ui.17.1",17,1,[1],true);
    UMSX_Properties("b","UMS.ui.17.2",17,2,[2],true);
    live.set(1,!initial);live.set(3,initial);
    UMSX_Properties("a","UMS.ui.18.3",18,3,[3],false);
    UMSX_Properties("b","UMS.ui.18.1",18,1,[1],false);
    if(table.has("UMS.VerifyError"))throw Error(table.get("UMS.VerifyError"));
    if(live.get(3)!==!initial || live.get(1)!==initial)throw Error("stale checkbox value");
    standard=false;
    UMSX_Properties("xml","UMS.ui.17.1",17,1,[1],true);
    if(bank.get("xmlProp64")!==initial)throw Error("lost explicit template property");
    standard=true;
    UMSX_Properties("missing","UMS.ui.19.1",19,1,[1],true);
}
if(reads.size!==4)throw Error("wrong seat count");
for(const key of ["17:1","17:2","18:3","18:1"]){
    if(reads.get(key)!==100)throw Error("missing capture or readback "+key);
}
""")
print("PASS live checkbox overrides initial state x100, player remap, no speculative XML or unset reads")

from xml.etree import ElementTree as ET
from ums_scenario.analysis.actions import adapter_id, route_xml
from ums_scenario.presentation import observed_calls

name="libNtve_gf_CreateDialogItemCheckBox"
call=name+'(panel,100,10,1,0,0,StringToText(""),Next());'
routed=observed_calls(call)
assert routed=="UMSX_"+call and observed_calls(routed)==routed
xml=ET.fromstring('<TriggerData><Element Type="FunctionCall"><FunctionDef Library="Ntve" Id="536FF98E"/></Element></TriggerData>')
route_xml(xml)
ref=xml.find("Element/FunctionDef")
assert ref.get("Library")=="A55E0401" and ref.get("Id")==adapter_id(name)
print("PASS checkbox script and XML constructor routing with single argument evaluation")

name="libNtve_gf_SetDialogItemHotkey"
call=name+"(NextButton(),NextKey(),PlayerGroupAll());"
assert observed_calls(observed_calls(call))=="UMSX_"+call
xml=ET.fromstring('<TriggerData><Element Type="FunctionCall"><FunctionDef Library="Ntve" Id="405648E4"/></Element></TriggerData>')
route_xml(xml)
ref=xml.find("Element/FunctionDef")
assert ref.get("Library")=="A55E0401" and ref.get("Id")==adapter_id(name)
print("PASS NativeLib hotkey script and XML route with single argument evaluation")

for suffix, action in [("TextWriteout", "DA95549D"), ("TextWriteoutDuration", "29F59B61")]:
    name = "libNtve_gf_SetDialogItem" + suffix
    call = name + "(NextLabel(),NextValue(),PlayerGroupAll());"
    assert observed_calls(observed_calls(call)) == "UMSX_" + call
    xml = ET.fromstring(f'<TriggerData><Element Type="FunctionCall"><FunctionDef Library="Ntve" Id="{action}"/></Element></TriggerData>')
    route_xml(xml)
    ref = xml.find("Element/FunctionDef")
    assert ref.get("Library") == "A55E0401" and ref.get("Id") == adapter_id(name)
print("PASS writeout configuration script and XML routes evaluate arguments once")

vm=quickjs.Context()
vm.eval("""
let table={},bank={},live={},reads=0,standard=true,kind=1,failed=false,error="";
const c_triggerControlTypeEditBox=7,c_triggerControlTypeSlider=1,c_triggerControlPropertyValue=8,c_triggerControlTypeProgressBar=3,
      c_triggerControlPropertyMinValue=2,c_triggerControlPropertyMaxValue=4;
const IntToString=String;
function DialogControlGetType(id){return kind}
function UMSX_StandardControl(id){return standard}
function DataTableValueExists(_,k){return k in table}
function DataTableGetInt(_,k){return table[k]}
function DataTableGetFixed(_,k){return table[k]}
function DataTableSetString(_,k,v){error=v}
function UMS_SaveReal(k,v){bank[k]=v}
function UMS_SaveInt(k,v){bank[k]=v}
function UMS_LoadInt(k){return bank[k]||0}
function UMS_LoadReal(k){return bank[k]}
function DialogControlGetPropertyAsFixed(id,prop,p){
    if(standard && kind===1 && (prop===2 || prop===4)) return prop===2?0:100;
    if (!standard || prop!==8 || kind!==1) throw Error("unsafe getter");
    reads++;
    return live[id+"."+p];
}
function UMSX_DialogControlSetPropertyAsFixed(id,prop,pg,value){
    if(!failed && prop===8) live[id+"."+pg[0]]=value;
}
"""+function("UMSX_ApplyRange")+function("UMSX_Properties"))
assert vm.eval("""
table.aProp=8;table.aProp8=42;live["1.1"]=0;
table.bProp=8;table.bProp8=9;live["1.2"]=2.25;
UMSX_Properties("left","a",1,1,[1],true);
UMSX_Properties("right","b",1,2,[2],true);
for(let i=0;i<100;i++){
 live["5.2"]=99;live["5.1"]=99;
 UMSX_Properties("left","c",5,2,[2],false);
 UMSX_Properties("right","d",5,1,[1],false);
 if(error || live["5.2"]!==0 || live["5.1"]!==2.25) throw Error("incorrect slider");
}
failed=true;live["5.1"]=7;UMSX_Properties("right","d",5,1,[1],false);
UMSX_Properties("absent","empty",1,1,[1],true);
standard=false;UMSX_Properties("xml","a",1,1,[1],true);
standard=true;kind=2;UMSX_Properties("other","b",1,2,[2],true);
bank.absentProp===14 && bank.absentProp2===0 && bank.absentProp4===100 && reads===204 && error==="Slider mismatch right P1" && bank.xmlProp8===42 && bank.otherProp8===9
""")
print("PASS slider live value, zero, seat remap and readback x100, XML and missing properties excluded")

assert vm.eval("""
let range;
DialogControlGetPropertyAsFixed=(id,prop,p)=>range[prop];
UMSX_DialogControlSetPropertyAsFixed=(id,prop,pg,v)=>{
 if(prop===2)range[2]=Math.min(v,range[4]);
 if(prop===4)range[4]=Math.max(v,range[2]);
 range[8]=Math.min(range[4],Math.max(range[2],prop===8?v:range[8]));
};
error="";
delete table.progressProp;
for(kind of [1,3]){
 for(let i=0;i<100;i++){
   if(i%3===0) delete table.progressProp;
   else table.progressProp=i%3===1?8:14;
   let lo=i%2?100:-100;
   range={2:lo,4:lo+20,8:lo+9};
   UMSX_Properties("bar","progress",1,1,[1],true);
   range={2:-lo,4:-lo+20,8:-lo};
   UMSX_Properties("bar","progress",2,2,[2],false);
   if(error || range[2]!==lo || range[4]!==lo+20 || range[8]!==lo+9)throw Error(error||"range");
 }
}
true
""")
print("PASS slider and progress ranges x200 across disjoint intervals and mapped seats")

vm.eval("const FixedToString=(v,n)=>v.toFixed(n);"+function("UMSX_RangeRow"))
assert vm.eval("""
delete table.progressProp;
range={2:-5,4:40,8:0};
for (kind of [1,3]) {
    if (UMSX_RangeRow(7,1)!=="0.00000 14 -5.00000 40.00000") throw Error("missing default range");
}
DialogControlGetPropertyAsFixed=()=>{throw Error("unexpected getter")};
standard=false;
if (UMSX_RangeRow(7,1)!=="") throw Error("XML");
standard=true;kind=2;
UMSX_RangeRow(7,1)===""
""")
print("PASS compact range baseline without prior writes and exclusion of foreign control types")

vm=quickjs.Context()
vm.eval("""
let table=new Map(),bank=new Map(),writes=[],standard=true,kind=1;
const c_triggerControlTypeImage=1,c_triggerControlTypeEditBox=2,c_triggerControlTypeSlider=101,c_triggerControlTypeProgressBar=102,c_triggerControlPropertyRotation=3;
function DialogControlGetType(){return kind}
function UMSX_StandardControl(){return standard}
function DataTableValueExists(_,k){return table.has(k)}
function DataTableGetInt(_,k){return table.get(k)}
function DataTableSetInt(_,k,v){table.set(k,v)}
function DataTableValueRemove(_,k){table.delete(k)}
function UMS_LoadInt(k){return bank.get(k)||0}
function UMS_SaveInt(k,v){bank.set(k,v)}
function UMSX_DialogControlSetPropertyAsInt(id,prop,pg,value){
    if(prop!==3 || pg!==2)throw Error("wrong property or seat");
    writes.push(value);
    table.set("bProp",(table.get("bProp")||0)|32);
    table.set("bProp32",value);
}
"""+function("UMSX_ApplyRange")+function("UMSX_Properties"))
vm.eval("""
for(let i=0;i<100;i++){
    bank.clear();table.clear();writes=[];
    UMSX_Properties("window","a",7,1,1,true);
    table.set("bProp",32|2048);table.set("bProp32",180);
    UMSX_Properties("window","b",9,2,2,false);
    UMSX_Properties("window","b",9,2,2,false);
    if(writes.join()!=="0"||table.get("bProp")!==2048||table.has("bProp32"))throw Error("future rotation");
    table.set("aProp",32);table.set("aProp32",i);
    UMSX_Properties("window","a",7,1,1,true);
    UMSX_Properties("window","b",9,2,2,false);
    if(writes[1]!==i)throw Error("lost explicit rotation");
    standard=false;bank.clear();
    UMSX_Properties("window","b",9,2,2,false);
    standard=true;kind=4;
    UMSX_Properties("window","b",9,2,2,false);
    kind=1;
    if(writes.length!==2)throw Error("template or non-image was reset");
}
""")
print("PASS temporal image rotation x100, remapped seat, explicit zero, untouched template and sibling bits")

# Exercise the real typed bank validator, independent of graph journal mocks.
vm=quickjs.Context()
vm.eval("""
let keys=new Set(),mask=0,error="";
const libA55E0401_gv_ums_src=1,libA55E0401_gv_ums_sec=2;
const IntToString=String;
const UMS_LoadInt=k=>k==="seatProp"?mask:0, UMS_LoadBool=()=>false;
const UMSX_BankKeyExists=(src,sec,key)=>keys.has(key);
const DataTableSetString=(_,key,msg)=>{error=msg};
"""+function("UMSX_ControlPayload"))
assert vm.eval("""
for(const bit of [32768,524288,1048576,16777216]) {
    mask=14|bit;
    const records=["FseatProp2","FseatProp4","FseatProp8","CseatProp"+bit];
    keys=new Set(records);
    if(!UMSX_ControlPayload("seat")) throw Error("complete payload");
    for(const key of records){
        keys.delete(key);
        keys.add("I"+key.slice(1));
        error="";
        if(UMSX_ControlPayload("seat") || !error.endsWith(key)) throw Error("accepted incorrect type "+key);
        keys.add(key);
    }
}
true
""")
print("PASS typed bank preflight rejects missing range and color keys even with integer substitutes")
