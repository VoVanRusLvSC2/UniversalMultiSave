"""Run projected window checks with seat changes, index mutations and broken payloads."""
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.verification.click_routes import describe, verify_click_routes

source = """
int[4] gv_host;
int[4][3] gv_item;
trigger gt_pick;
void Create(int w){DialogCreate(w,100,c_anchorTop,0,0,false);}
void Build(int i,int j){
    Create(77);
    gv_host[i]=DialogLastCreated();
    DialogControlCreate(gv_host[i],c_triggerControlTypeButton);
    gv_item[i][j]=DialogControlLastCreated();
    DialogControlSetEnabled(gv_item[i][j],PlayerGroupAll(),false);
}
bool Pick(bool conditions,bool actions){
    int j=1;
    if(EventDialogControl()==gv_item[EventPlayer()][j]){return true;}
    return false;
}
void InitMap(){
    gt_pick=TriggerCreate("Pick");
    TriggerAddEventDialogControl(gt_pick,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
}
"""
code,report=generate(source,[],[],expanded=True)
assert not index(code)["errors"]
rows=report.splitlines()
assert "GraphControl49" in report and "IndexedClick49" in report, rows
def check(body):
    stream=list(tokens(body))
    ends=pairs(stream)
    verify_live_owners(stream,ends,rows)
    verify_click_routes(stream,ends,rows)
code += source
check(code)
for old in ("UMSF49_VerifyWindow(k,gv_host[i0])", "gv_host[i0]=UMSF49_ResolveWindow", "UMSF49_GraphControl(k,0,", "UMSF49_GraphControl(k,gv_item", "gv_item[EventPlayer()][j]"):
    assert old in code
    try:
        check(code.replace(old, "Bad"+old,1))
    except ValueError:
        continue
    raise AssertionError(old)
for extra in ("Opaque(gv_item[i][j]);", "DialogControlSetPositionRelative(gv_item[i][j],PlayerGroupAll(),0,1,2,3,4);"):
    _,bad=generate(source.replace("Create(77);","Create(77);"+extra),[],[],expanded=True)
    assert "GraphControl49" not in bad

def check_indexed_box():
    demo = source.replace("DialogControlCreate(gv_host[i],c_triggerControlTypeButton);",
        'libNtve_gf_CreateDialogItemCheckBox(gv_host[i],30,30,c_anchorTop,0,0,StringToText(""),false);'
    ).replace("EventTypeClick", "EventTypeChecked")
    generated, log = generate(demo, [], [], expanded=True)
    key = "Control\tgv_item[i0][i1]\t"
    assert "Supported\t"+key in log and "GraphControl49\t"+key in log, log
    assert log.count("ProjectedChecked49\t"+key) == 1 and "IndexedClick49\t"+key not in log
    def verify(text, report):
        stream = list(tokens(generated + text))
        ends = pairs(stream)
        verify_live_owners(stream, ends, report.splitlines())
        verify_click_routes(stream, ends, report.splitlines())
    verify(demo, log)
    stripped = "\n".join(r for r in log.splitlines() if not r.startswith("ProjectedChecked49\t"))
    for text, rows in [(demo.replace("EventTypeChecked", "EventTypeClick"), log),
                       (demo.replace("[EventPlayer()][j]", "[EventPlayer()][i]"), log),
                       (demo, stripped)]:
        try:
            verify(text, rows)
        except ValueError:
            continue
        raise AssertionError("invalid indexed checkbox listener")
    print("PASS indexed Checked without Click, refuses a changed event, index or missing route")

check_indexed_box()
import quickjs
from widget_vm48 import install
from ums_scenario.templates import galaxy
vm=quickjs.Context()
install(vm,galaxy("GraphControl49").replace("string issue;",'string issue="";'))
install(vm,galaxy("StockPart50"))
vm.eval("""
let attachment=103;
let UMSX_StandardControl=id=>id===child;
const DialogControlGetRelativeControl=()=>attachment, DialogControlGetWidth=()=>55, DialogControlGetHeight=()=>32;
const c_triggerControlTypeButton=1,c_triggerControlTypeLabel=3,c_maxPlayers=3,c_triggerControlTypeImage=2,c_triggerControlTypeCheckBox=4,c_triggerControlTypeEditBox=7,c_playerTypeUser=1,c_playerStatusActive=1;
const bank=new Map(),table=new Map(),errors=[];
let parent,child,kind;
const UMS_LoadInt=k=>bank.get(k)||0, UMS_LoadBool=k=>!!bank.get(k);
const UMS_LoadString=k=>bank.get(k)??"",UMS_LoadColor=UMS_LoadString;
const DialogControlGetType=id=>kind,DialogControlGetDialog=id=>id===child?parent:0;
const PlayerType=()=>1,PlayerStatus=()=>1,UMS_GetMappedPlayer=p=>3-p,IntToString=String;
const DataTableValueExists=(_,k)=>table.has(k),DataTableGetString=(_,k)=>table.get(k);
const DataTableGetInt=DataTableGetString,DataTableGetBool=DataTableGetString,DataTableGetColor=DataTableGetString;
const DataTableSetString=(_,k,v)=>errors.push(v);
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
const UMSX_BankKeyExists=(a,b,k)=>bank.has(k.replace(/^(NameT|[SCIB])/,""));
const DataTableGetFixed=DataTableGetString, UMS_LoadReal=UMS_LoadInt;
function UMSX_FadePayload(k){return !bank.has(k+"now") || bank.has(k+"left")}
function UMSX_ControlPayload(k){
    if(kind===c_triggerControlTypePulldown)return UMS_LoadInt(k+"Prop")===0;
    return bank.has(k+(kind===2?"Prop4096":kind===4?"Prop64":kind===7?"Prop128":"Prop16"));
}
for(kind of [2,3,4])for(let n=0;n<100;n++){
    bank.clear();table.clear();
    parent=n+10;child=n+200;
    bank.set("kRaw48",kind+2);bank.set("kSeats48",7);
    for(let p=1;p<=2;p++){
        const key="ku"+p,id="UMS.ui."+child+"."+(3-p);
        const row=kind===4?{Prop:64,Prop64:n%2===1}:kind===2?{Prop:7168,Image:p===1?"":"art",C:p,Prop1024:0,Prop2048:1,Prop4096:false}:{Prop:16,Prop16:""};
        for(const [suffix,v] of Object.entries({Type:kind+1,Flags:10,HasW:true,full:1,pos:"0 0 0 0",HasImage:kind===2,HasC:kind===2,...row}))
            bank.set(key+suffix,v);
        for(const [suffix,v] of Object.entries(row))table.set(id+suffix,v);
    }
    if(kind===2 || kind===3) {
        const linked=before=>UMSF50_StockPart("k",child,kind,"host",child+2,"slot",103,before);
        bank.set("hostLive",true);bank.set("slotLive",true);
        for(let p=1;p<=2;p++){
            bank.set("ku"+p+"rel","slot");
            bank.set("ku"+p+"H",32); bank.set("ku"+p+"W",55);
        }
        if(!linked(true) || !linked(false))throw Error("startup attachment");
        bank.set("ku2rel","other");
        if(linked(true))throw Error("wrong bank anchor accepted");
        bank.set("ku2rel","slot");
        attachment=104;
        if(linked(false))throw Error("relative handle from another slot");
        attachment=103;
        if(!linked(false))throw Error("repeated startup attachment");
        if(!UMSF50_StockPart("empty",0,kind,"host",child+2,"",0,false) ||
            UMSF50_StockPart("empty",child,kind,"host",child+2,"",0,false))throw Error("unexpected cell");
        const artwork=kind===2 ? UMSF49_ArtworkImage : UMSF49_ArtworkLabel;
        if(!artwork("k",0,true)||!artwork("k",child,false))throw Error("artwork seat transfer");
        bank.set("ku1Type",0);
        if(artwork("k",0,true))throw Error("missing artwork type");
        bank.set("ku1Type",kind+1);
        if(artwork("k",child+1,false))throw Error("invalid artwork handle");
        if(!artwork("k",child,false))throw Error("repeated artwork readback");
    }
    if(kind===3) {
        const shared=(before)=>UMSF49_SharedLabel("k",before?0:child,before);
        if(shared(true))throw Error("accepted missing style and tint");
        for(let p=1;p<=2;p++){
            const key="ku"+p,id="UMS.ui."+child+"."+(3-p);
            bank.set(key+"HasC",true);
            for(const [suffix,v] of Object.entries({Prop:272,Prop256:"Title",C:p-1})){
                bank.set(key+suffix,v);table.set(id+suffix,v);
            }
        }
        if(!shared(true)||!shared(false))throw Error("shared label seat transfer");
        const target="UMS.ui."+child+".2C";
        table.set(target,42);
        if(shared(false))throw Error("accepted future tint");
        table.set(target,0);
        if(!shared(false))throw Error("zero tint lost");
        for(let p=1;p<=2;p++){
            const key="ku"+p,id="UMS.ui."+child+"."+(3-p);
            bank.set(key+"HasC",false);bank.set(key+"Prop",16);table.set(id+"Prop",16);
            for(const suffix of ["C","Prop256"]){bank.delete(key+suffix);table.delete(id+suffix)}
        }
    }
    bank.set("kSlot47",2);bank.set("kUILive",true);
    if(!UMSF49_Registered("k",child,parent,kind,false))throw Error("registered slot");
    bank.set("kUILive",false);
    if(UMSF49_Registered("k",0,0,kind,true))throw Error("changed lifetime");
    bank.set("kSlot47",1);
    if(UMSF49_Registered("k",child,parent,kind,false))throw Error("retired slot");
    const check=()=>UMSF49_GraphControl("k",child,parent,kind,false);
    if(!UMSF49_GraphControl("k",0,0,kind,true)||!check()||!check())throw Error(errors);
    const journal="UMS.ui."+child+".1";
    if(kind===2){
        bank.set("ku2Prop2048",0);
        if(check())throw Error("future blend survived rollback");
        table.set(journal+"Prop2048",0);
        if(!check())throw Error("zero blend lost after seat transfer");
        table.delete(journal+"Prop2048");
        if(check())throw Error("missing blend treated as zero");
        bank.set("ku2Prop2048",1);table.set(journal+"Prop2048",1);
    }
    const original=bank.get("ku2Prop");
    for(const [bit,sample,wrong] of [[32768,0,1],[524288,0,1],[1048576,0,1],[16777216,0,1],[262144,false,true],[131072,false,true]]){
        bank.set("ku2Prop",original|bit);table.set(journal+"Prop",original|bit);
        bank.set("ku2Prop"+bit,sample);table.set(journal+"Prop"+bit,sample);
        if(!check())throw Error("zero or false was lost");
        table.set(journal+"Prop"+bit,wrong);
        if(check())throw Error("stale property "+bit);
        table.delete(journal+"Prop"+bit);
        if(check())throw Error("missing restored property "+bit);
        bank.delete("ku2Prop"+bit);
    }
    bank.set("ku2Prop",original);table.set(journal+"Prop",original);
    bank.delete("ku2pos");
    if(check())throw Error("missing position");
    bank.set("ku2full",2);bank.delete("ku2HasW");
    if(!check())throw Error("stretch without explicit size");
    bank.set("ku2F",80);bank.set("ku2left",4);bank.set("ku2now",0);
    const f="UMS.fade."+child+".1";
    table.set(f,80);table.set(f+"D",4);table.set(f+"E",8);table.set(f+"S",0);
    if(!check())throw Error("zero fade sample");
    table.set(f+"D",3);
    if(check())throw Error("duration mismatch");
    bank.delete("ku2left");
    if(UMSF49_GraphControl("k",0,0,kind,true))throw Error("missing duration");
    bank.delete("ku2F");bank.delete("ku2now");table.delete(f);
    const suffix=kind===2?"Prop4096":kind===4?"Prop64":"Prop16";
    table.delete("UMS.ui."+child+".1"+suffix);
    if(check())throw Error("missing journal");
    bank.delete("ku2"+suffix);
    if(UMSF49_GraphControl("k",0,0,kind,true))throw Error("missing bank payload");
}
""")
print("PASS indexed clicks, preflight, projected seat journals and missing records x100")

history=galaxy("FamilyHistory50")
start=history.index("bool UMSF50_OldChild(")
install(vm,history[start:history.index("\n}",start)+2])
vm.eval("""
const UMSX_CheckStock47=()=>{};
const c_triggerControlPropertyEditText=128,c_triggerControlTypeProgressBar=8;
const DialogControlGetPropertyAsString=(id,prop,p)=>table.get("UMS.ui."+id+"."+p+"Prop"+prop);
for(let n=0;n<100;n++){
    bank.clear();table.clear();
    parent=n+10;child=n+200;kind=c_triggerControlTypeEditBox;
    const edit=(before,host=parent)=>UMSF49_Built("k",before?0:child,host,kind,before,false);
    if(edit(true))throw Error("missing child marker");
    bank.set("kChild",1);
    if(!edit(true)||edit(false))throw Error("stale edit box");
    bank.set("kChild",2);bank.set("kSeats48",7);
    for(let p=1;p<=2;p++){
        const key="ku"+p,id="UMS.ui."+child+"."+(3-p);
        const text=p===1?"":"user input "+n;
        const row={Type:kind+1,Flags:10,HasW:true,full:1,pos:"0 0 0 0",Prop:128,Prop128:text};
        for(const [suffix,v] of Object.entries(row))bank.set(key+suffix,v);
        table.set(id+"Prop",128);table.set(id+"Prop128",text);
    }
    if(!edit(true)||!edit(false)||edit(false,parent+1))throw Error("edit box owner or remap");
    const archived=(phase,host=parent)=>UMSF50_OldChild("k",phase,host,kind);
    bank.set("kRaw48",kind+2);
    const projected=(before,host=parent)=>UMSF49_GraphControl("k",before?0:child,host,kind,before);
    if(!projected(true)||!projected(false)||projected(false,parent+1))throw Error("projected owner");
    table.set("UMS.key.k",child);
    if(!archived(1)||!archived(2)||archived(2,parent+1))throw Error("wrong previous edit owner");
    table.set("UMS.ui."+child+".1Prop128","seed");
    if(edit(false)||archived(2)||projected(false))throw Error("constructor text replaced user input");
    bank.delete("ku1Prop128");
    if(edit(true)||archived(1)||projected(true))throw Error("absent string and empty string must differ");
}
""")
print("PASS direct and archived edit input, swapped seats, wrong parent, missing and empty text x100")

# Exercise the mod writer and reader, including the absence of an override.
from pathlib import Path
lists=(Path(__file__).resolve().parents[1]/"mod/tracked/Banks.galaxy").read_text("utf-8-sig")
for name in ("UMSX_ListValid","UMSX_ListPayload"):
    start=lists.index("bool "+name+"(")
    install(vm,lists[start:lists.index("\n}",start)+2])
vm.eval("""
const DialogControlGetItemCount=(id,p)=>table.get(id+"."+p+".count");
const DialogControlGetSelectedItem=(id,p)=>table.get(id+"."+p+".pick");
for(let n=0;n<100;n++){
    bank.clear();table.clear();
    parent=n+10;child=n+200;kind=c_triggerControlTypePulldown;
    const archived=(phase,host=parent)=>UMSF50_OldChild("k",phase,host,kind);
    bank.set("kRaw48",kind+2);bank.set("kSeats48",7);
    table.set("UMS.key.k",child);
    for(let p=1;p<=2;p++){
        const key="ku"+p,id=child+"."+(3-p);
        const row={Type:kind+1,Flags:10,HasW:true,full:1,pos:"0 0 0 0",Prop:0,
            List:3,ObservedRows48:3,Selected:p,L1:"first",L2:"second"};
        for(const [suffix,v] of Object.entries(row))bank.set(key+suffix,v);
        table.set("UMS.ui."+id+"Prop",0);
        table.set(id+".count",2);table.set(id+".pick",p);
    }
    if(!archived(1)||!archived(2)||archived(2,parent+1))throw Error("archived list identity");
    table.set(child+".1.pick",1);
    if(archived(2))throw Error("selection from another seat");
    table.set(child+".1.pick",2);table.set(child+".1.count",1);
    if(archived(2))throw Error("list lost a row");
    for(const suffix of ["Selected","List","ObservedRows48","L2"]){
        const k="ku2"+suffix,prior=bank.get(k);
        bank.delete(k);
        if(archived(1))throw Error("accepted missing "+k);
        bank.set(k,prior);
    }
}
""")
print("PASS archived list selection, seat remap, row count and incomplete records x100")
src=(Path(__file__).resolve().parents[1]/"mod/tracked/TechnologyAndScenes.galaxy").read_text("utf-8-sig")
start=src.index("void UMSX_Appearance(")
install(vm,src[start:src.index("\n}",start)+2].replace("playergroup pg","int pg"))
vm.eval("""
let uxUnknown=0, standard=true, art;
const c_triggerControlPropertyImage=4;
UMSX_StandardControl=()=>standard;
const UMSX_Properties=()=>{};
const UMS_SaveBool=(k,v)=>bank.set(k,v),UMS_SaveString=UMS_SaveBool;
const DataTableValueRemove=(_,k)=>table.delete(k);
function UMSX_DialogControlSetPropertyAsString(id,prop,pg,value){
 if(prop!==4)throw Error("wrong property");
 table.set("UMS.ui."+id+"."+pg+"Image",value);
 art=value;
}
kind=c_triggerControlTypeButton;
for(let n=0;n<100;n++)for(const value of [undefined,"","old"]){
 bank.clear();table.clear();
 const key="UMS.ui.9.1Image";
 if(value!==undefined)table.set(key,value);
 UMSX_Appearance("b",9,1,1,true);
 for(let i=0;i<2;i++){
  UMSX_DialogControlSetPropertyAsString(9,4,1,"future");
  UMSX_Appearance("b",9,1,1,false);
  if(table.get(key)!==value || art!==(value||""))throw Error("wrong artwork");
 }
}
bank.clear();standard=false;
UMSX_DialogControlSetPropertyAsString(9,4,1,"inherited");
UMSX_Appearance("b",9,1,1,false);
if(art!=="inherited")throw Error("XML artwork cleared");
""")
print("PASS button artwork missing, empty, changed and inherited x100")

install(vm,galaxy("GraphHistory49"))
vm.eval("""
let previous=1;
function UMSF48_DisplacedCount(){return previous}
function UMSF48_PreviousId(){return 0}
bank.clear();bank.set("kOld48",2);bank.set("kOld.1Raw48",1);
if(!UMSF49_GraphHistory("k",0,1,true)||!UMSF49_GraphHistory("k",9,1,false))throw Error("vacant");
previous=0;
if(UMSF49_GraphHistory("k",9,1,false))throw Error("history lost");
bank.delete("kOld.1Raw48");
if(UMSF49_GraphHistory("k",0,1,true))throw Error("missing historical record");
""")
print("PASS projected history count, vacant slots and lost records")

# Every constructor must establish a style. One slot using an inherited
# style rules out an unconditional family-wide replay contract.
style="libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),\"panel\",PlayerGroupAll());"
with_style=source.replace("DialogControlSetEnabled(",style+"DialogControlSetEnabled(")
_,proof=generate(with_style,[],[],expanded=True)
assert "GraphControl49" in proof, proof
offset=with_style.replace("Create(77);","int offset=0; Create(77);").replace(style,"offset+=20;"+style.replace("DialogControlLastCreated()", "gv_item[i][j]"))
offset=offset.replace("DialogControlSetEnabled(gv_item[i][j],PlayerGroupAll(),false);","")
assert not index(offset.replace("offset+=20;", "j+=1;"))["widgets"]["rawControls"]
_,proof=generate(offset,[],[],expanded=True)
assert "GraphControl49" in proof, proof
mixed=with_style+"""
void Alternative(int i,int j){
    DialogControlCreate(gv_host[i],c_triggerControlTypeButton);
    gv_item[i][j]=DialogControlLastCreated();
}
"""
_,proof=generate(mixed,[],[],expanded=True)
assert "GraphControl49" not in proof
print("PASS constructor baselines intersect across alternative origins")

from ums_scenario.analysis.ui_graph import UIGraph, OwnerEdge

graph=UIGraph(edges={name:OwnerEdge("panel","panel",()) for name in ("a","b","c","d")})
facts={"widgetOwners":[[name] for name in graph.edges],
       "relativeControls":[(0,"b"),(1,"c"),(3,"unknown")]}
graph.bind_layout(facts)
assert graph.anchors=={"a":{"b"},"b":{"c"}}
facts["relativeControls"].append((2,"a"))
graph.bind_layout(facts)
assert not graph.anchors
print("PASS chained placements reject missing and cyclic anchors")

for axis in ("EventPlayer()", "IntLoopCurrentDeprecated()", "j"):
    original="EventDialogControl()==gv_item[EventPlayer()][j]"
    operand="gv_item["+axis+"][j]"
    reverse=source.replace(original,operand+"==EventDialogControl()")
    script, log=generate(reverse,[],[],expanded=True)
    assert "ReverseClick49" in log and "GraphControl49" in log, log
    rows=log.splitlines()
    check(script+reverse)
    for wrong in ("1+"+operand,"gv_item[0][j]"):
        try:
            check(script+reverse.replace(operand+"==",wrong+"=="))
        except ValueError:
            continue
        raise AssertionError(wrong)
print("PASS reversed click expressions preserve array axes and reject arithmetic or changed targets")

checkbox=source.replace("DialogControlCreate(gv_host[i],c_triggerControlTypeButton);",
    'libNtve_gf_CreateDialogItemCheckBox(gv_host[i],20,20,c_anchorTop,0,0,StringToText(""),false);')
assert "GraphControl49" not in generate(checkbox,[],[],expanded=True)[1]
checkbox=checkbox.replace(
    "c_triggerControlEventTypeClick);","c_triggerControlEventTypeClick); TriggerAddEventDialogControl(gt_pick,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeChecked);")
script,log=generate(checkbox,[],[],expanded=True)
assert "GraphControl49" in log, log
rows=log.splitlines()
check(script+checkbox)
rows=log.replace("libNtve_gf_CreateDialogItemCheckBox","Unknown").splitlines()
try:
    check(script+checkbox)
except ValueError:
    pass
else:
    raise AssertionError("unchecked checkbox origin")
print("PASS projected checkbox requires a proven stock factory")

scalar_exclusion=source.replace("int[4][3] gv_item;", "int gv_item;").replace("gv_item[i][j]", "gv_item").replace(
    "EventDialogControl()==gv_item[EventPlayer()][j]", "EventDialogControl()!=gv_item")
facts=index(scalar_exclusion)["widgets"]
assert facts["excludedClicks"]==[["Pick","gv_item"]]
assert not index(scalar_exclusion.replace("int j=1;", "int gv_item;"))["widgets"]["excludedClicks"]
assert not index(scalar_exclusion.replace("!=gv_item","!=gv_item+1"))["widgets"]["excludedClicks"]
excluded=source.replace("EventDialogControl()==", "EventDialogControl()!=")
script,log=generate(excluded,[],[],expanded=True)
assert "ExcludedClick49" in log and "GraphControl49" in log, log
rows=log.splitlines()
check(script+excluded)
try:
    check(script+source)
except ValueError:
    pass
else:
    raise AssertionError("negated click condition became equality")
print("PASS exclusion comparison preserves click polarity")

# Scratch IDs can feed a relative position without escaping the builder.
placement = """
int[5] gv_window;
int[5] gv_base;
int[5] gv_overlay;
void Place(int i) {
    int tmp;
    DialogControlCreate(gv_window[i],c_triggerControlTypeImage);
    tmp=DialogControlLastCreated();
    gv_base[i]=DialogControlLastCreated();
    DialogControlCreate(gv_window[i],c_triggerControlTypeImage);
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,tmp,c_anchorTop,0,0);
    gv_overlay[i]=DialogControlLastCreated();
}
"""
def handles(script):
    facts=index(script)["widgets"]
    return {facts["widgetOwners"][row[0]][0] for row in facts["rawControls"]}
assert "gv_base[]" in handles(placement)
assert "gv_base[]" not in handles(placement.replace("int tmp;", "int tmp; int alias;").replace("gv_overlay[i]=", "alias=tmp; gv_overlay[i]="))
assert "gv_base[]" not in handles(placement.replace("c_anchorTop,tmp", "c_anchorTop,tmp+1"))
# Reusing the temporary for another pair must not join their lifetimes.
second = placement.split("int tmp;")[1].split("}")[0].replace("gv_base", "gv_next").replace("gv_overlay", "gv_last")
reuse = "int[5] gv_next; int[5] gv_last; " + placement.replace("}", second+"}")
assert {"gv_base[]", "gv_next[]"} <= handles(reuse)
escaped = reuse.replace("int tmp;", "int tmp; int alias;").replace("gv_last[i]=", "alias=tmp; gv_last[i]=")
assert "gv_next[]" not in handles(escaped)
assert "gv_base[]" in handles(escaped)
print("PASS placement scratch alias requires direct local consumption and no escapes")

for control,op,arg in [("Label","Color","Color(0,0,0)"),("Button","AcceptMouse","false"),("Button","ClickOnDown","true"),
                       ("Button","AllowedMouseButtons","0"),("Image","DesaturationColor","Color(0,0,0)")]:
    case=source.replace("TypeButton","Type"+control)+f"""
void SetFuture(int i,int j){{
    libNtve_gf_SetDialogItem{op}(gv_item[i][j],{arg},PlayerGroupSingle(i));
}}
"""
    script,log=generate(case,[],[],expanded=True)
    assert "StockSample49" in log, log
    rows=log.splitlines()
    check(script+case)
    for operation in ("UMSF49_SampleLive(k,", "UMSF49_SampleRecord(k,0,", "UMSF49_SampleRecord(k,gv_item"):
        try:
            check(script.replace(operation,"Missing(k,")+case)
        except ValueError:
            continue
        raise AssertionError(operation)
print("PASS stock property typed capture, preflight and readback routing")

predicate=source.replace("[4][3]","[4]").replace("gv_item[i][j]", "gv_item[i]").replace(
    "EventDialogControl()==gv_item[EventPlayer()][j]", "Clicked(j)").replace(
    "bool Pick(", "bool Clicked(int slot){return EventDialogControl()==gv_item[slot];} bool Pick(")
script,log=generate(predicate,[],[],expanded=True)
assert "PredicateClick49" in log and "GraphControl49" in log, log
rows=log.splitlines()
check(script+predicate)
for changed in (predicate.replace("Clicked(j)", "Clicked(1)"),predicate+"void Other(){Clicked(2);}"):
    try:
        check(script+changed)
    except ValueError:
        continue
    raise AssertionError("unverified dispatch")
for changed in (predicate+"void Other(){Clicked(2);}",predicate.replace("return EventDialogControl","Wait(1.0,0);return EventDialogControl")):
    assert "PredicateClick49" not in generate(changed,[],[],expanded=True)[1]
print("PASS click predicate requires one synchronous caller with the same argument")

step="""
struct Menu { int[3][4] base; int[3][4] icon; int[3] offset; int gap; };
Menu gv_m;
int gv_dialog;
void Build(int i,int j){
    DialogControlCreate(gv_dialog,c_triggerControlTypeImage);
    gv_m.base[i][j]=DialogControlLastCreated();
    DialogControlCreate(gv_dialog,c_triggerControlTypeImage);
    gv_m.icon[i][j]=DialogControlLastCreated();
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,gv_m.base[i][j],c_anchorTop,0,0);
    gv_m.offset[i]+=gv_m.gap;
    DialogControlCreate(gv_dialog,c_triggerControlTypeLabel);
}
"""
assert "gv_m.icon[][]" in handles(step)
for mutation in ("gv_m.offset[j]+=gv_m.gap","gv_m.offset[i]+=Other()","gv_m.icon[i][j]+=gv_m.gap"):
    assert "gv_m.icon[][]" not in handles(step.replace("gv_m.offset[i]+=gv_m.gap",mutation))
print("PASS sibling spacing requires matching prefix and pure disjoint operands")
