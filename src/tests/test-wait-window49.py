"""Resume the correct local dialog through named children after ID recycling."""
import quickjs

from ums_scenario.compiler.frames import frame_io
from ums_scenario.compiler.wait_windows import plan_windows
from ums_scenario.templates import galaxy
from widget_vm48 import install


worker = """
// 🛰 offset
bool UMSW_Run1(){
    int host;
    if(uwSlot>0){host=uwDataint1[uwSlot];}
    if(uwPc==0){
        host=c_invalidDialogId;
        DialogCreate(1,2,0,0,0,true);
        host=DialogLastCreated();
        libNtve_gf_CreateDialogItemImage(host,1,1,0,0,0,null,"",0,true,null,0);
        first=UMSL47_Claim("A1111111111111111",true,UMSL47_DialogControlLastCreated());
        libNtve_gf_CreateDialogItemImage(host,1,1,0,0,0,null,"",0,true,null,0);
        second=UMSL47_Claim("A2222222222222222",true,UMSL47_DialogControlLastCreated());
    }
    if(uwPc==0){uwDataint1[uwSlot]=host;}
    UMSL47_DialogDestroy(host);
    return true;
}
"""


def workers(body):
    return {1: ("gt_Panel", body, 1, {"int": 1}),
            2: ("gt_Plain", "bool UMSW_Run2(){return true;}", 1, {"int": 1})}


for old, new in (("second=", "first="), ("2222222222222222", "1111111111111111"),
                 ("=host;", "=0;"), ("host=c_invalidDialogId;", "host=Other();"),
                 ("(host,1", "(other,1"), ("uwPc==0", "uwPc==1")):
    assert not plan_windows(workers(worker.replace(old, new)), None)[1], new

report = []
code = frame_io(workers(worker), [], window_report=report)
assert len(report)==1 and "host=DialogLastCreated(); UMSW49_TagWindow(host,1);" in code
assert 'owner==1 && !UMSW49_CheckWindow(k+"int1"' in code
assert "else { UMS_SaveInt(k,uwDataint1[i]); }" in code
assert "else { uwDataint1[i]=UMS_LoadInt(k); }" in code
vm = quickjs.Context()
for module in ("WidgetIdentity", "WidgetSlot", "WaitWindow49"):
    install(vm, galaxy(module))
start = code.index("void UMSW_Fields(")
install(vm, code[start:code.index("\n}",start)+2])
vm.eval("""
let state=new Map(), bank=new Map(), parent=10, uwOwner=[0,1,2], uwDataint1=[0,10,77];
const a="A1111111111111111",b="A2222222222222222",IntToString=String;
function DataTableValueExists(_,k){return state.has(k)}
function DataTableSetInt(_,k,v){state.set(k,v)}
function DataTableGetInt(_,k){return state.get(k)||0}
function DataTableSetBool(_,k,v){state.set(k,v)}
function DataTableGetBool(_,k){return !!state.get(k)}
function DataTableSetString(_,k,v){state.set(k,v)}
function UMS_SaveString(k,v){bank.set(k,v)}
function UMS_LoadString(k){return bank.get(k)||""}
function UMS_SaveInt(k,v){bank.set(k,v)}
function UMS_LoadInt(k){return bank.get(k)||0}
function UMS_LoadBool(k){return !!bank.get(k)}
function DialogControlGetDialog(id){return parent}
function DialogDestroy(id){}
function spawn(site){
    UMSW49_TagWindow(parent,site);
    UMSL47_Claim(a,true,UMSL47_RegisterControl(23));
    UMSL47_Claim(b,true,UMSL47_RegisterControl(24));
}
bank.set(a+"UILive",true);bank.set(b+"UILive",true);
spawn(1);
UMSW_Fields(1,"p",true);
UMSW_Fields(2,"q",true);
if(bank.get("pint1")!==a+"."+b||bank.get("qint1")!==77)throw Error("wrong bank payload");
if(!UMSW49_CheckWindow("pint1",a,b))throw Error("preflight");
for(let n=0;n<100;n++){
    UMSL47_DialogDestroy(parent);
    if(UMSW49_Window(1,a,b)!==0)throw Error("retired window");
    spawn(3);
    if(UMSW49_Window(1,a,b)!==0)throw Error("foreign site");
    UMSL47_DialogDestroy(parent);
    parent++;
    spawn(1);
    UMSW_Fields(1,"p",false);
    if(uwDataint1[1]!==parent||uwOwner[1]!==1)throw Error("wrong rebind");
}
bank.delete(b+"UILive");
if(UMSW49_CheckWindow("pint1",a,b))throw Error("missing field");
parent++;
UMSL47_Claim(b,true,UMSL47_RegisterControl(24));
UMSW_Fields(1,"p",false);
if(uwOwner[1]!==0||!state.has("UMS.VerifyError"))throw Error("split hosts");
""")
print("PASS typed window handoff, mixed owners, new IDs, split and stale hosts x100")

from ums_scenario.frontend.calls import tokens, pairs
from ums_scenario.verification.wait_windows import verify_wait_windows


def verify(text, rows):
    stream = list(tokens(text))
    return verify_wait_windows(stream, pairs(stream), rows)


assert verify(code, report) == 1
for source, rows in ((code, []), (code.replace("UMSW49_CheckWindow(k+", "Wrong(k+"), report),
                     (code.replace("UMSW49_TagWindow(host,1)", "Wrong(host,1)"), report),
                     (code.replace("UMSW49_Window(1,", "Wrong(1,"), report)):
    try:
        verify(source, rows)
    except ValueError:
        continue
    raise AssertionError("accepted corrupt window binding")
print("PASS packed local window inventory and negative mutations")
