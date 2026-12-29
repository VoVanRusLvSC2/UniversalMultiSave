"""Exercise generated marker restore branches with a stale LastCreated ID."""
from types import SimpleNamespace
import quickjs
from ums_scenario.rewind import objective_pings


source="""
int gv_marker;
void Begin(){
    libNtve_gf_CreatePingFacingAngle(PlayerGroupAll(), "Beacon", UnitGetPosition(NextUnit()), Color(0,0,0), 524287.0, 270.0);
    gv_marker = PingLastCreated();
}
"""
code, fields=objective_pings(source,SimpleNamespace(capture=[],restore=[]))
assert fields==["gv_marker"] and "NextUnit" not in code
ctx=quickjs.Context()
ctx.eval("""
let gv_marker=0,live=true,serial=100,fail=false,updates=[],removed=[],reason="";
function PingLastCreated(){return 99;}
let attached=false,target=null,current=null,visible=true,ignore=false;
let duration=3, timed=true;
const libA55E0401_gv_ums_src=1,libA55E0401_gv_ums_sec="selected";
function UMSX_BankKeyExists(b,s,k){return timed && k.endsWith("Duration");}
function PingGetDuration(){return duration;}
function UMS_LoadReal(){return 3;}
function UMS_LoadBool(k){return k.endsWith("Attached")?attached:k.endsWith("Live")?live:true;}
function UMS_LoadUnit(){return target;}
function PingGetUnit(id){if(id<=0)throw Error("invalid ping");return current;}
function PingIsVisible(){return visible;}
function UMS_LoadPoint(){return 11;}
function UMS_LoadColor(){return 22;}
function PlayerGroupAll(){return 33;}
function PingCreate(group,model,point,color,time){
    if(group!==33 || model!=="Beacon" || point!==11 || color!==22 || time!==524287)throw Error("bad arguments");
    if(fail)return 0;
    current=null;
    return ++serial;
}
function DataTableSetString(global,key,value){
    if(!global || key!=="UMS.VerifyError")throw Error("wrong channel");
    reason=value;
}
function UMS_PingState(key,id,save){
    if(id!==serial || save)throw Error("foreign marker");
    if(!ignore){current=target;visible=true;}
    updates.push(id);
}
function PingDestroy(id){removed.push(id);}
"""+code.replace("void ","function ").replace("    int umsrPrevious;", "    let umsrPrevious;").replace("    unit umsrTarget;", "    let umsrTarget;"))
ctx.eval("""
for(let i=0;i<100;i++){
    live=true;
    fail=true;
    reason="";
    UMSR_LoadPings();
    if(gv_marker!==0 || !reason.startsWith("Marker creation failed") || updates.length!==2*i)
        throw Error("silent failure");
    fail=false;
    reason="";
    UMSR_LoadPings();
    UMSR_LoadPings();
    if(gv_marker!==101+i || reason || updates.length!==2*i+2)throw Error("recreated twice");
    live=false;
    UMSR_LoadPings();
    UMSR_LoadPings();
    if(gv_marker!==0 || removed.length!==i+1 || removed[i]!==101+i)throw Error("wrong removal");
}
""")
print("PASS direct marker handle x100, failed creation never adopts a previous marker, repeated restore and removal")

ctx.eval("""
const originalExists=UMSX_BankKeyExists;
const saved=new Map();
function UMS_SaveInt(k,v){saved.set(k,v);}
function UMS_SaveBool(k,v){saved.set(k,v);}
function UMS_LoadInt(k){return saved.get(k);}
UMSX_BankKeyExists=(b,s,k)=>k.endsWith("Vacant") && saved.has(k.slice(1));
for(const empty of [-1,0,-12]){
    gv_marker=empty;
    UMSR_SavePings();
    gv_marker=++serial;
    const before=removed.length;
    UMSR_LoadPings();
    UMSR_LoadPings();
    if(gv_marker!==empty || removed.length!==before+1 || removed[before]!==serial)
        throw Error("wrong empty marker or repeated destruction");
}
UMSX_BankKeyExists=originalExists;
""")
print("PASS zero and negative empty markers survive a future creation and repeated rollback")


ctx.eval("""
live=true;
UMSR_LoadPings();
const old=gv_marker;
current=42; target=null; fail=true;
UMSR_LoadPings();
if(gv_marker!==old || removed.includes(old) || !reason.includes("creation failed"))throw Error("lost previous");
fail=false; reason="";
UMSR_LoadPings();
if(gv_marker===old || !removed.includes(old) || current!==null || reason)throw Error("future attachment");
attached=true;
UMSR_LoadPings();
if(!reason.includes("target missing"))throw Error("silent missing target");
reason="";target=31;
UMSR_LoadPings();
if(current!==31 || reason)throw Error("target remap");
ignore=true;visible=false;
UMSR_LoadPings();
if(!reason.includes("mismatch"))throw Error("rejected visibility");
visible=true;current=12;reason="";
UMSR_LoadPings();
if(!reason.includes("mismatch"))throw Error("rejected attachment");
""")
print("PASS marker rebind, future attachment reset, missing target and failed readback")


for mode,model in [("true","PingObjective"),("false","PingBonus")]:
    mission=f"""
    int gv_marker;
    void Begin(){{
        libVCMI_gf_CreateObjectivePing(
            {mode},UnitGetPosition(UnitFromId(42)),StringExternal("Objective"));
        gv_marker=PingLastCreated();
    }}
    """
    def build(src):
        return objective_pings(src,SimpleNamespace(capture=[],restore=[]))
    shell,fields=build(mission)
    assert fields==["gv_marker"]
    assert 'gv_marker=PingCreate(PlayerGroupAll(),"'+model+'",UMS_LoadPoint(' in shell
    assert "UMS_PingState" in shell and not any(x in shell for x in
        ["PingLastCreated","UnitFromId","UnitGetPosition","StringExternal","TriggerExecute","libVCMI_"])
    assert not build(mission+"void libVCMI_gf_CreateObjectivePing(bool x,point y,text z){Reward();}")[1]
print("PASS campaign objective and bonus use the saved location without firing the library sound trigger")


mixed="""
int gv_first;
int gv_middle;
int gv_last;
void Make() {
    libVCMI_gf_CreateObjectivePing(true,P(),Caption());
    gv_first=PingLastCreated();
    PingCreate(
        PlayerGroupAll(),"Beacon",P(),Tint(),0.0);
    gv_middle=PingLastCreated();
    libVCMI_gf_CreateObjectivePing(false,P(),Caption());
    gv_last=PingLastCreated();
}
"""
snippet,slots=build(mixed)
assert slots==["gv_first","gv_middle","gv_last"],slots
assert 'gv_middle=PingCreate(PlayerGroupAll(),"Beacon",UMS_LoadPoint(' in snippet
assert 'P()' not in snippet and 'Tint()' not in snippet and 'Caption()' not in snippet
for bad in [mixed.replace('Tint(),0.0','Tint(),2.0'),mixed.replace('"Beacon"','Dynamic()'),
            mixed.replace('gv_middle=','Yield();gv_middle='),mixed+"void Alias(){gv_middle=Other();}"]:
    assert "gv_middle" not in build(bad)[1]
print("PASS AST preserves mixed objective order without rerunning original expressions")


from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_marker_state
from ums_scenario.parser.lexer import tokens,pairs


def verify_marker(script):
    stream=list(tokens(script))
    verify_marker_state(stream,pairs(stream),["PersistentMarker\tPing\t"+slot for slot in slots])


verify_marker(snippet)
for broken in [snippet.replace("MarkerVacancy50","Missing"),snippet.replace("UMS_SaveInt(", "Skipped("),
               snippet.replace("UMS_LoadInt(", "Ignored("),snippet.replace("MarkerTiming50","Missing"),snippet.replace("PingGetDuration(gv_first)","0.0"),
               snippet.replace("gv_first=PingCreate(","gv_first=PingLastCreated();PingCreate("),
               snippet.replace("PingIsVisible(gv_middle)","PingIsVisible(gv_last)"),
               snippet.replace("gv_last=umsrPrevious;","/* gv_last=umsrPrevious; */"),
               snippet.replace("PingGetUnit(gv_first)!=null","false"),
               snippet.replace("UMSR_SavePings","Other")]:
    try:
        verify_marker(broken)
    except ValueError:
        continue
    raise AssertionError("packed marker corruption missed")
print("PASS packed marker verification catches stale ID, missing capture, wrong readback and absent rollback")


from ums_scenario.rewind import marker_preflight
from ums_scenario.templates import Lifecycle
from ums_scenario.frontend.recovery_ast import verify_worker
import re
import hashlib

events=Lifecycle()
assert marker_preflight([],events)=="" and not events.install
projection=marker_preflight(["gv_marker","gv_ping[1]"],events)
assert events.install==['UMSX_Bind(24,TriggerCreate("UMSR_CheckMarkers"));']
verify_worker(projection)
from ums_scenario.verification.marker_series import verify_preflight
binding = events.install[0]
document = projection + "\n" + binding
verify_preflight(list(tokens(document)), ["gv_marker", "gv_ping[1]"], {})
for broken in (projection, document + binding, document.replace("UMSR_MarkerTuple(", "SkipTuple(", 1),
               document.replace("UMSR_MarkerNumber(d)", "true"), document.replace("UMSX_Bind(24", "UMSX_Bind(25")):
    try:
        verify_preflight(list(tokens(broken)), ["gv_marker", "gv_ping[1]"], {})
    except ValueError:
        continue
    raise AssertionError("Corrupt marker preflight accepted")
test=quickjs.Context()
test.eval("""
let rows=new Map(),reason="",libA55E0401_gv_ums_src=1,libA55E0401_gv_ums_sec="selected";
function libA55E0401_gf_GuiGet(k){return rows.get(k)??"";}
const libA55E0401_gf_GuiInt=k=>Number(rows.get(k))|0;
const StringLength=s=>s.length,StringSub=(s,a,b)=>s.slice(a-1,b),StringWord=(s,i)=>s.split(" ")[i-1];
const StringToInt=s=>Number(s)|0,IntToString=String;
const StringFind=(s,v)=>s.indexOf(v)+1;
const libA55E0401_gf_GuiSessionKey=k=>k,libA55E0401_gf_GuiSpawnSite=u=>u.site;
const DataTableValueExists=(_,k)=>rows.has(k),DataTableGetUnit=(_,k)=>rows.get(k),DataTableGetInt=DataTableGetUnit;
const UnitIsValid=u=>u.valid,UnitIsAlive=u=>u.live,UnitGetTag=u=>u.tag;
function UMSX_BankKeyExists(b,section,k){return b===1 && section==="selected" && rows.has(k);}
function DataTableSetString(_,k,msg){if(k!=="UMS.Block")throw Error("wrong channel");reason=msg;}
"""+projection.replace("bool UMSR_", "function UMSR_").replace("string k)", "k)").replace("string value)", "value)").replace(
    "bool testConds,bool runActions", "testConds,runActions").replace("    string ","    let ").replace("    unit ","    let ").replace("    int ","    let "))
key="Marker"+hashlib.sha256(b"gv_marker").hexdigest()[:16]
other="Marker"+hashlib.sha256(b"gv_ping[1]").hexdigest()[:16]
test.set("key",key)
test.set("other",other)
assert test.eval("""
function valid(){reason="";return UMSR_CheckMarkers(false,true);}
if(!UMSR_CheckMarkers(true,false)||valid())throw Error("phase or empty record");
rows.set("B"+key+"Live","0");
rows.set("B"+other+"Live","0");
if(!valid())throw Error("absent markers");
rows.set("BMarkerVacancy50","1");
if(valid())throw Error("missing empty marker record");
rows.set("I"+other+"Vacant","0");
for(const invalid of ["123","-0","-001","1.5","", "2147483648"]){
    rows.set("I"+key+"Vacant",invalid);
    if(valid())throw Error("invalid empty marker "+invalid);
}
rows.set("I"+key+"Vacant","-1");
if(!valid())throw Error("valid negative sentinel");
rows.delete("BMarkerVacancy50");
rows.delete("I"+key+"Vacant");
rows.delete("I"+other+"Vacant");
rows.set("B"+key+"Live","1");
for(const p of ["B","I","R"]) rows.set(p+key,"0");
rows.set("P"+key,"-3.12500 0 -0.5 270");
rows.set("C"+key,"100 0 15.00024 100");
for(const suffix of ["D","S","R"])rows.set("F"+key+suffix,"0");
rows.set("NameT"+key,"");rows.set("B"+key+"Attached","0");
if(!valid())throw Error("legacy record without duration");
for (const name of ["P"+key,"C"+key,"F"+key+"S","F"+key+"R","F"+key+"D","I"+key]) {
    const original=rows.get(name);
    const tuple=["P","C"].includes(name[0]);
    const invalid=tuple ? ["0","0 1 2","0 1 2 3 4","0 - 0 1","1  2 3 4","1.2.3 0 0 0"]
                        : ["broken","--1","1 0","1.2.3","1.000001","1e4"];
    for(const value of invalid) {
        rows.set(name,value);
        if(valid())throw Error("accepted damaged "+name+" "+value);
    }
    rows.set(name,original);
    if(!valid())throw Error("rejecting repaired "+name);
}
rows.set("BMarkerTiming50","1");
if(valid())throw Error("missing duration");
for(const v of ["","-2","3..1","abc","0x20","524288","1.234567",".1","2."]) {
    rows.set("F"+key+"Duration",v);
    if(valid())throw Error("malformed duration "+v);
}
for(const v of ["0","524287","2.12500"]) {
    rows.set("F"+key+"Duration",v);
    if(!valid())throw Error("valid duration "+v);
}
for(const [k,v] of [...rows]){
 if(k==="BMarkerTiming50")continue;
 rows.delete(k);
 if(valid()||!reason.includes(k.includes(other)?other:key))throw Error("missing "+k);
 rows.set(k,v);
}
rows.set("count","4");rows.set("R"+key,"4");
if(valid())throw Error("detached but has unit");
rows.set("B"+key+"Attached","1");
if(!valid())throw Error("valid target");
for(const bad of ["-1","5","01","abc","4x","D 23 home"]){
 rows.set("R"+key,bad);
 if(valid())throw Error("bad target "+bad);
}
rows.set("rev","3");rows.set("Check",42);rows.set("checkselected3",42);
rows.set("dead23",{valid:true,live:false,site:"home",tag:23});
if(!valid())throw Error("same-session dead target");
rows.set("checkselected3",43);
if(valid())throw Error("old session");
rows.set("checkselected3",42);
rows.get("dead23").live=true;
!valid()
""")
print("PASS marker preflight rejects each missing key, invalid host, preserves empty tooltip and explicit absence")

from ums_scenario.rewind import persistent_arrays
from ums_scenario.analysis.vision import presentation_owners
free=source.replace("524287.0","0.0")+"\nvoid End(){PingDestroy(gv_marker);}"
def proof(text):
    return persistent_arrays(text,scalar=True,strict=True)
assert proof(free)
for altered in [free.replace("0.0, 270","524287.0, 270"), free+"void Leak(){Other(gv_marker);}",
                free+"void All(){PingDestroyAll();}",free.replace("PingDestroy(gv_marker);","")]:
    assert not proof(altered)
output,ids=objective_pings(free,SimpleNamespace(capture=[],restore=[]))
assert "Persistent marker mismatch" in output
bound=output+"PingDestroy(gv_marker); gv_marker=0;"
assert presentation_owners(free,bound,"",ids,output)["gv_marker"].startswith("Checked permanent")
assert not presentation_owners(free,bound.replace("Persistent marker mismatch",""),"",ids)["gv_marker"].startswith("Checked permanent")
ctx.eval("""
function PingGetPosition(){return 11;}
function PointGetX(p){return p;}
function PointGetY(p){return p;}
function PingGetColor(){return 22;}
function ColorGetComponent(c,i){return c+i;}
function PingGetDepth(){return 3;}
function PingGetScale(){return 3;}
let rotation=3;
function PingGetRotation(){return rotation;}
function UMS_LoadReal(){return 3;}
"""+output.replace("void ","function ").replace("    int umsrPrevious;", "    let umsrPrevious;").replace("    unit umsrTarget;", "    let umsrTarget;"))
ctx.eval("""
live=true;fail=false;attached=false;target=null;current=null;visible=true;ignore=false;gv_marker=serial;
for(let i=0;i<100;i++){
    rotation=3;reason="";UMSR_LoadPings();if(reason)throw Error(reason);
    rotation=2;UMSR_LoadPings();if(!reason.startsWith("Persistent marker mismatch"))throw Error("rotation");
}
""")
print("PASS permanent marker readback and rejected rotation loss x100, escapes and finite lifetime excluded")

ctx.eval("""
rotation=3;duration=2;reason="";UMSR_LoadPings();
if(!reason.startsWith("Marker duration mismatch"))throw Error("missed timing conflict");
timed=false;reason="";UMSR_LoadPings();if(reason)throw Error(reason);
""")
print("PASS marker duration readback, missing data and legacy records")

finite = source + "void Release(){PingDestroy(gv_marker);}"
timed_code, ids = objective_pings(finite, SimpleNamespace(capture=[], restore=[]))
assert "Timed marker mismatch" in timed_code and not proof(finite)
bound = timed_code + "PingDestroy(gv_marker); gv_marker=0;"
assert "expiry clock unverified" in presentation_owners(finite, bound, "", ids, timed_code)["gv_marker"]
for escape in ["Other(gv_marker);", "PingDestroyAll();", "PingSetUnit(gv_marker,EventUnit());"]:
    invalid = finite + "void Escape(){" + escape + "}"
    assert not persistent_arrays(invalid, scalar=True, strict="readback")
ctx.eval(timed_code.replace("void ", "function ").replace("    int umsrPrevious;", "    let umsrPrevious;")
         .replace("    unit umsrTarget;", "    let umsrTarget;"))
ctx.eval("""
let point=11,tint=22;
function PingGetPosition(){return point;}
function PingGetColor(){return tint;}
timed=true;duration=3;
for(let i=0;i<100;i++){
    gv_marker=0;reason="";UMSR_LoadPings();if(reason)throw Error(reason);
    const old=gv_marker;
    for(const bad of ["point","color","missing"]) {
        point=bad==="point"?10:bad==="missing"?null:11;
        tint=bad==="color"?21:22;
        reason="";UMSR_LoadPings();
        if(!reason.startsWith("Timed marker mismatch"))throw Error(bad);
    }
    point=11;tint=22;reason="";UMSR_LoadPings();
    if(reason || gv_marker!==old)throw Error("unexpected replacement");
}
""")
print("PASS finite marker position and tint readback x100, expiry clock stays unverified")

# Every member of a record array needs its own concrete saved readback.
array="""
struct Group {int[3] icons;};
Group gv_ui;
void Make() {
    PingCreate(PlayerGroupAll(),"Main",Point(1,2),Color(1,2,3),0.0);
    gv_ui.icons[0]=PingLastCreated();
    PingSetTooltip(PingLastCreated(),StringExternal("Info"));
    libVCMI_gf_CreateObjectivePing(true,Point(3,4));
    gv_ui.icons[2]=PingLastCreated();
}
void Done() { PingDestroy(gv_ui.icons[0]); PingDestroy(gv_ui.icons[2]); }
"""
def family(text):
    return objective_pings(text,SimpleNamespace(capture=[],restore=[]))
body, fields=family(array)
assert body.count("Persistent marker mismatch")==2
released=" ".join(f"PingDestroy({f}); {f}=0;" for f in fields)
owners=presentation_owners(array,released,"",fields,body)
assert owners["gv_ui.icons[]"].startswith("Checked permanent")
assert not presentation_owners(array,released,"",fields,body,{"gv_ui"})["gv_ui.icons[]"].startswith("Checked")
for extra in ("Use(gv_ui);","Use(gv_ui.icons);","Use(gv_ui.icons[1]);",
              "gv_ui.icons[i]=c_invalidPingId;","PingSetUnit(PingLastCreated(),u);"):
    assert "Persistent marker mismatch" not in family(array+"void Leak(){"+extra+"}")[0]
rows=[f"PersistentMarker\tPing\t{f}\tFactory" for f in fields]
rows.append("Supported\tPing\tgv_ui.icons[i0]\t"+owners["gv_ui.icons[]"])
for valid,script in [(True,body),(False,body.replace("PingGetRotation(gv_ui.icons[2])","0.0"))]:
    stream=list(tokens(script))
    try:
        verify_marker_state(stream,pairs(stream),rows)
    except ValueError:
        assert not valid
    else:
        assert valid
print("PASS record marker arrays, whole-object aliases, dynamic writes and individual packed checks")
