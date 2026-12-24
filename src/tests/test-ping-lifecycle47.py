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
function UMS_LoadBool(){return live;}
function UMS_LoadPoint(){return 11;}
function UMS_LoadColor(){return 22;}
function PlayerGroupAll(){return 33;}
function PingCreate(group,model,point,color,time){
    if(group!==33 || model!=="Beacon" || point!==11 || color!==22 || time!==524287)throw Error("bad arguments");
    return fail ? 0 : ++serial;
}
function DataTableSetString(global,key,value){
    if(!global || key!=="UMS.VerifyError")throw Error("wrong channel");
    reason=value;
}
function UMS_PingState(key,id,save){
    if(id!==serial || save)throw Error("foreign marker");
    updates.push(id);
}
function PingDestroy(id){removed.push(id);}
"""+code.replace("void ","function "))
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
