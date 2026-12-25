"""Exercise the actual mod and preflight under seat changes and corrupt records."""
from pathlib import Path
import quickjs
from widget_vm48 import install
from ums_scenario.templates import galaxy
from ums_scenario.frontend.recovery_ast import index

mod = (Path(__file__).resolve().parents[1]/"mod/Values.galaxy").read_text("utf-8-sig")
window = mod[mod.index("void UMS_WindowState("):mod.index("// Restore only properties of a ping")]
check = galaxy("WindowRecord49")
assert not index(window+check)["errors"]
vm = quickjs.Context()
install(vm,check)
install(vm,window)
vm.eval("""
let bank=new Map(), seats=0, error="", ignored=false, border=0;
const c_maxPlayers=5, ums_dest=[0,3,1,0,2], c_playerTypeUser=1,c_playerStatusActive=1;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0,ums_src=0,ums_sec=0;
const UMSX_BankKeyExists=(_,s,k)=>bank.has(k),UMS_LoadInt=k=>bank.get("I"+k)||0;
const UMS_LoadBool=k=>bank.get("B"+k),UMS_SaveInt=(k,v)=>bank.set("I"+k,v);
const DataTableValueExists=()=>false,DataTableSetString=(_,k,v)=>error=v;
const PlayerType=()=>1,PlayerStatus=()=>1,IntToString=String;
const UMSX_WindowBorder=()=>border,UMSX_TimerWindowShowBorder=(_,v)=>border=v?1:2;
function PlayerGroupSingle(p){if(!p)throw Error("dropped seat");return p}
function TimerWindowVisible(w,p){return !!(seats&(1<<p))}
function TimerWindowShow(w,p,v){if(!ignored) seats=v?seats|(1<<p):seats&~(1<<p)}
function valid(){return UMSF49_WindowRecord("x")}
if(valid())throw Error("missing presence");
bank.set("BxLive",false);
if(!valid())throw Error("absent window");
bank.set("BxLive",true);
for(let i=0;i<100;i++){
    seats=i%2?2:0; border=i%3;
    UMS_WindowState("x",5,true);
    if(!valid())throw Error("hidden or visible window");
    seats=22;
    UMS_WindowState("x",7,false);
    if(error||seats!==(16+(i%2?8:0)))throw Error(error||"wrong seat");
    TimerWindowShow(7,3,i%2===0);
    ignored=true;
    UMS_WindowState("x",7,false);
    if(!error.includes("player 3"))throw Error("undetected failed restore");
    ignored=false;error="";
}
for(const [k,v] of [["Ix",1],["Ix",32],["IxWindowBorder",3]]){
    const old=bank.get(k);
    bank.set(k,v);
    if(valid())throw Error("bad value "+k);
    bank.delete(k);
    if(valid())throw Error("lost "+k);
    bank.set(k,old);
}
""")
print("PASS window visibility x100, mapped and dropped seats, invalid masks and ignored writes")

from ums_scenario.fields import generate
source="""timer[3] gv_clocks;
int[3] gv_widgets;
void Build(int i) {
    TimerWindowCreate(gv_clocks[i],StringExternal("Title"),true,false);
    gv_widgets[i] = TimerWindowLastCreated();
}
"""
code, report = generate(source, (), (), expanded=True)
assert "TimerWindow" in report
proof = code.split("bool UMS_AutoCheckFields(")[-1].split("return true;")[0]
assert "int i0;" in proof and "UMSF49_WindowRecord(k)" in proof, proof
assert not index(code)["errors"]
