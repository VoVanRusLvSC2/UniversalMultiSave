"""Exercise the actual finite marker clock and its checked packed uses."""
import quickjs
from ums_scenario.compiler.marker_clocks import observe, key, render
from ums_scenario.rewind import objective_pings, marker_preflight
from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.frontend.recovery_ast import index
from check_compiled import verify_marker_state
from widget_vm48 import install

source="""
int gv_pin;
void Begin() {
    libNtve_gf_CreatePingFacingAngle(PlayerGroupAll(),"Alert",Point(1,2),Color(1,2,3),524287.0,90.0);
    gv_pin=PingLastCreated();
}
void Done(){PingDestroy(gv_pin);}
"""
_,fields=objective_pings(source,None)
clocks={}
main,workers=observe(source,"",source,{},fields,clocks)
assert clocks=={"gv_pin":(1,"524287.0")}
assert not main
adapter,_=objective_pings(source,None,clocks)
packed=workers+adapter+marker_preflight(fields,None,clocks)
assert not index(packed)["errors"]
rows=["PersistentMarker\tPing\tgv_pin\tManaged","MarkerClock50\tPing\tgv_pin\t1\t524287.0"]
def check(code):
    stream=list(tokens(code))
    verify_marker_state(stream,pairs(stream),rows)

check(packed)
for a,b in (("UMSP50_Record1()", "Wrong()"),("UMSP50_Arm1(PingLastCreated()", "Wrong(PingLastCreated()"),
            ("PingSetDuration(gv_pin","Wrong(gv_pin"),("GameGetMissionTime()","0.0")):
    assert a in packed
    try:
        check(packed.replace(a,b))
    except ValueError:
        continue
    raise AssertionError(a)
for other in ({"lib":"Use(gv_pin);"},{}):
    duplicate="" if other else source
    table={}
    observe(source,source,duplicate,other,fields,table)
    assert not table

vm=quickjs.Context()
body=render("MarkerClock50","gv_pin",clocks["gv_pin"])
install(vm,body.replace("fixed ","int ").replace("int umsp50","let umsp50"))
vm.eval("""
let now=50000,bank={},name="@key";
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec="A";
function UMSX_BankKeyExists(b,s,k){return k.slice(1) in bank;}
function GameGetMissionTime(){return now;}
function UMS_LoadBool(k){return !!bank[k];}
function UMS_LoadReal(k){return bank[k]||0;}
UMSP50_Arm1(4,524287);
now+=17;
let remain=UMSP50_Left1(4);
if(remain!==524270 || UMSP50_Left1(3)!==-1)throw Error('age');
bank[name+'Live']=true;
bank[name+'Duration']=524287;
bank[name+'Remaining']=remain;
for(let i=0;i<100;i++){
    if(!UMSP50_Record1())throw Error('record');
    now+=25;
    UMSP50_Arm1(i+1,remain);
    now+=5;
    if(UMSP50_Left1(i+1)!==remain-5)throw Error('wrong expiry');
}
delete bank[name+'Remaining'];
if(UMSP50_Record1())throw Error('missing remaining');
UMSP50_Arm1(2,5);
now+=6;
if(UMSP50_Left1(2)!==0)throw Error('expired');
""".replace("@key",key("gv_pin")))
print("PASS marker clock, moved worker, 100 jumps, expired and corrupted records")
