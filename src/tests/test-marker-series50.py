"""Two suspended calls can retain distinct pings despite one map field."""
import quickjs
from widget_vm48 import install
from ums_scenario.analysis.vision import presentation_owners
from ums_scenario.compiler.marker_clocks import observe,key,render
from ums_scenario.rewind import objective_pings,marker_preflight
from ums_scenario.waits import wait_worker
guard="// Actions\nif (!runActions) {return true;}\n"
actions="""
libNtve_gf_CreatePingFacingAngle(PlayerGroupAll(),"Alert",Point(1,2),Color(1,2,3),524287.0,90.0);
gv_pin=PingLastCreated();
do {
    Wait(0.1,c_timeGame);
    PingSetPosition(PingLastCreated(),Point(3,4));
} while (false);
return true;
"""
source="int gv_pin;\nvoid Begin(){"+actions+"}\nvoid Done(){PingDestroy(gv_pin);}"
_,fields=objective_pings(source,None)
worker=wait_worker("gt_A",guard+actions,1,markers=fields,timed_markers=set(fields))[0]
clocks={}
main,workers=observe(source,"",worker,{},fields,clocks)
adapter,_=objective_pings(source,None,clocks)
packed=workers+adapter+marker_preflight(fields,None,clocks)

from ums_scenario.frontend.recovery_ast import index
from check_compiled import verify_marker_state
from ums_scenario.parser.lexer import tokens,pairs
assert not index(packed)["errors"]
rows=["PersistentMarker\tPing\tgv_pin\tManaged",'MarkerSeries50\tPing\tgv_pin\t"Alert"', 'MarkerClock50\tPing\tgv_pin\t1\t524287.0']
def check(t,metadata=rows):
 stream=list(tokens(t))
 verify_marker_state(stream,pairs(stream),metadata)
check(packed)


assert len(clocks['gv_pin'])==3
from ums_scenario.rewind import persistent_arrays
for bad in ("void Drop(){gv_pin=c_invalidPingId;}", "fixed GameGetMissionTime(){return 1.0;}",
            "void Untracked(){Other(gv_pin);}"):
    assert not persistent_arrays(source+bad,scalar=True,strict="readback")

rows.append("Supported\tPing\tgv_pin\tChecked marker generations. Readback")
check(packed)
for a,b in (("uwMarkerSerial=uwDataint1", "uwMarkerSerial=uwDataint2"),
            ("uwDataint1[uwSlot]=uwMarkerSerial", "uwDataint1[uwSlot]=0"),
            ("PingSetPosition(uwMarkerRef,", "PingSetPosition(gv_pin,"),
            ("UMSM50_Valid", "Missing"),
            ("UMSM50_History", "Absent"),
            ("PingSetDuration(id,left)", "PingSetDuration(id,1)")):
    assert a in packed
    try:
        check(packed.replace(a,b))
    except ValueError:
        continue
    raise AssertionError(a)

verified = set()
def verdict(runtime, module, excluded=()):
    return presentation_owners(source, 'PingDestroy(gv_pin); gv_pin=0;', "", fields,
                               module, excluded, clocks=clocks,workers=runtime,verified=verified)["gv_pin"]
history=adapter+marker_preflight(fields,None,clocks)
assert verdict(workers, history).startswith("Checked marker generations.")
assert verified == {"gv_pin"}
assert not verdict(workers,history,{"gv_pin"}).startswith("Checked")
assert not verified
assert not verdict(workers.replace("UMSM50_Resolve","Missing"),history).startswith("Checked")
assert not verdict(workers,history.replace("UMSM50_History","Missing")).startswith("Checked")
assert not verified
print("PASS marker history cross-checks both worker directions, payload, links and expiry")

# Classification must use the producer's evidence, never the label.
from ums_scenario.fields import generate
from ums_scenario.analysis.globals import ScriptState

for checked, label in [
    (False, "Checked permanent marker with static model and scoped destruction"),
    (True, "A revised diagnostic"),
]:
    scripts = ScriptState()
    if checked:
        scripts.verified_markers.add("gv_pin")
    _, report = generate(
        "int gv_pin;\nvoid Begin(){gv_pin=PingLastCreated();}\n", (), (),
        expanded=True, scripts=scripts, owners={"gv_pin": label},
    )
    status = "Supported" if checked else "Partial"
    assert f"{status}\tPing\tgv_pin\t{label}" in report.splitlines()

vm=quickjs.Context()
vm.eval("""
let gv_pin=-1,now=0,serial=0,restored=0,last=0,reason="", refuse=false;
const c_invalidPingId=-1,gt_A=1,c_timeGame=0,libA55E0401_gv_ums_src=1,libA55E0401_gv_ums_sec=1;
const bank=new Map(),table=new Map(),pins=new Map(),edits=[];
const uwStep=[],uwDeadline=[],uwDataint1=[];
const GameGetMissionTime=()=>now,IntToString=String;
const UMS_IsLoading=()=>false,UMSX_Held=()=>false,UMSW_Claim=()=>restored;
function UMSW_Park(owner,step,delay){
    const slot=uwStep.length+1;
    uwStep[slot]=step;uwDeadline[slot]=delay;
    return slot;
}
function UMSW_Sleep(){return restored>0}
const PlayerGroupAll=()=>1,Point=(x,y)=>x*10+y,Color=()=>123;
const PointGetX=p=>p,PointGetY=p=>p,ColorGetComponent=(c,i)=>c+i;
const UMS_SaveReal=(k,x)=>bank.set("F"+k,x);
const UMS_SaveBool=(k,x)=>bank.set("B"+k,x);
const UMS_SaveInt=(k,x)=>bank.set("I"+k,x);
const UMS_LoadReal=k=>bank.get("F"+k)||0;
const UMS_LoadInt=k=>bank.get("I"+k)||0;
const UMS_LoadBool=k=>!!bank.get("B"+k);
const UMS_LoadPoint=k=>bank.get("P"+k);
const UMS_LoadColor=k=>bank.get("C"+k);
const UMS_LoadUnit=()=>null;
const UMSX_BankKeyExists=(a,b,k)=>bank.has(k);
const UMSR_MarkerRecord=k=>bank.has("P"+k)&&bank.has("F"+k+"Duration");
const DataTableGetInt=(_,k)=>table.get(k)??0,DataTableGetFixed=DataTableGetInt;
const DataTableSetInt=(_,k,v)=>table.set(k,v),DataTableSetFixed=DataTableSetInt;
const DataTableValueRemove=(_,k)=>table.delete(k),DataTableValueExists=(_,k)=>table.has(k);
function DataTableSetString(_,k,v){reason=v}
function PingCreate(group,model,pt,color,span){
    if(model!=="Alert"||span<=0||!pt)throw Error("bad factory");
    if(refuse)return 0;
    last=++serial;
    pins.set(last,{pt,color,span,finish:now+span});
    return last;
}
const libNtve_gf_CreatePingFacingAngle=PingCreate,PingLastCreated=()=>last;
function pin(id){
    if(!pins.has(id)||pins.get(id).finish<=now)throw Error("retired handle "+id);
    return pins.get(id);
}
function PingSetDuration(id,n){let p=pin(id);p.span=n;p.finish=now+n}
function PingDestroy(id){pin(id);pins.delete(id)}
const PingGetUnit=id=>{pin(id);return null},PingIsVisible=id=>!!pin(id);
const PingGetPosition=id=>pin(id).pt,PingGetDuration=id=>pin(id).span,PingGetColor=id=>pin(id).color;
const PingGetDepth=()=>2,PingGetScale=()=>3,PingGetRotation=()=>90;
function PingSetPosition(id,x){pin(id).pt=x;edits.push(id)}
function UMS_PingState(k,id,save){
    const p=pin(id);
    if(save){
        UMS_SaveBool(k,true);UMS_SaveReal(k+"Duration",p.span);UMS_SaveReal(k+"D",2);
        UMS_SaveReal(k+"S",3);UMS_SaveReal(k+"R",90);
        bank.set("P"+k,p.pt);bank.set("C"+k,p.color);
    }else{
        p.pt=UMS_LoadPoint(k);p.color=UMS_LoadColor(k);PingSetDuration(id,UMS_LoadReal(k+"Duration"));
    }
}
function require(ok){if(!ok)throw Error("bad generation "+reason)}
""")
spec=clocks["gv_pin"]
script=workers+adapter+render("MarkerSeriesCheck50","gv_pin",spec)
install(vm,script.replace("fixed ","int ").replace("unit umsrTarget;","int umsrTarget;")
        .replace("int umsp50","let umsp50").replace("int umsm50","let umsm50"))
vm.eval("""
umsm50Serial@key=0;umsm50Count@key=0;
const valid=UMSM50_Valid@key;
UMSR_SavePings();
require(valid());
UMSW_Run1();UMSR_LoadPings();
require(gv_pin===-1&&pins.size===0&&table.size===0);
uwStep.length=0;
UMSW_Run1();
const initial=gv_pin;
now=10;
UMSW_Run1();
const latest=gv_pin;
now=20;
bank.clear();UMSR_SavePings();
require(valid()&&bank.get("I@keyOlder")===1);
for(const [field,bad] of [["I@keyOld1Serial",2],["I@keySerial",0],["F@keyOld1Remaining",0],["I@keyOlder",2]]){
    const old=bank.get(field);
    bank.set(field,bad);require(!valid());bank.set(field,old);
}
for (let n=0;n<100;n++){
    restored=0;now+=25;
    UMSW_Run1();
    require(pins.size===3);
    UMSR_LoadPings();
    require(!reason&&pins.size===2&&table.size===4);
    const prev=UMSM50_Resolve@key(1,gv_pin);
    require(prev>0&&prev!==gv_pin&&prev!==initial&&latest!==gv_pin);
    require(pin(prev).pt===12&&pin(gv_pin).pt===12);
    require(pin(prev).span===524267&&pin(gv_pin).span===524277);
    restored=1;UMSW_Run1();
    require(edits.at(-1)===prev&&pin(prev).pt===34&&pin(gv_pin).pt===12);
    restored=3;UMSW_Run1();
    require(edits.at(-1)===gv_pin&&pin(gv_pin).pt===34);
}
now+=524269;
const hits=edits.length;
restored=1;UMSW_Run1();require(edits.length===hits);
bank.clear();UMSR_SavePings();require(valid()&&bank.get("I@keyOlder")===0);
UMSR_LoadPings();require(!reason&&table.size===0);
""".replace("@key",key("gv_pin")))
print("PASS two suspended marker generations x100, future removal, expired IDs and corrupt history")
