"""Exercise the actual generated frame codec and window preparation hook."""
import quickjs

from ums_scenario.compiler.frames import frame_io
from widget_vm48 import install


worker = """
bool UMSW_Run1(){
    int host;
    int bg;
    if(uwSlot>0){host=uwDataint1[uwSlot];}
    if(uwPc==0){
        host=c_invalidDialogId;
        DialogCreate(1,2,c_anchorCenter,0,0,true);
        host=DialogLastCreated();
        DialogSetImageVisible(host,false);
        DialogSetVisible(host,PlayerGroupAll(),true);
        libNtve_gf_CreateDialogItemImage(host,1,1,0,0,0,StringToText(""),"@art",0,true,Color(1,2,3),0);
        bg=DialogControlLastCreated();
        DialogControlFadeTransparency(bg,PlayerGroupAll(),0.0,60.0);
        libNtve_gf_CreateDialogItemImage(host,1,1,0,0,0,StringToText(""),"a",0,true,Color(1,2,3),0);
        gv_first=UMSL47_Claim("A1111111111111111",true,UMSL47_DialogControlLastCreated());
        libNtve_gf_CreateDialogItemImage(host,1,1,0,0,0,StringToText(""),"b",0,true,Color(1,2,3),0);
        gv_second=UMSL47_Claim("A2222222222222222",true,UMSL47_DialogControlLastCreated());
    }
    if(uwPc==0){uwDataint1[uwSlot]=host;}
    if(uwPc==1){
        libNtve_gf_CreateDialogItemLabel(host,3,4,0,0,0,StringToText(""),Color(1,2,3),false,0.0);
        gv_more[1]=UMSL47_Claim("A3333333333333333"+"_"+IntToString(1),true,UMSL47_DialogControlLastCreated());
    }
    UMSL47_DialogDestroy(host);
    return true;
}
"""


def compile_panel(source):
    rows = []
    code = frame_io({1: ("gt_Panel", source, 1, {"int": 1})}, [], window_report=rows)
    return rows, code


for old, new in (("Color(1,2,3)", "Color(Reward(),2,3)"), ("0.0,60.0", "1.0,60.0"),
                 ("gv_more[1]", "gv_more[i]"), ("DialogSetVisible(host", "Escape(host);DialogSetVisible(host")):
    assert not any(row.startswith("WindowRecipe49") for row in compile_panel(worker.replace(old, new))[0])

rows, code = compile_panel(worker)
assert "WindowRecipe49\t1\tuwDataint1\t4" in rows
assert '"@art"' in code
vm = quickjs.Context()
from ums_scenario.templates import galaxy
for name in ("WidgetIdentity", "WidgetSlot", "WaitWindow49", "WindowReuse55"):
    install(vm, galaxy(name))
for fn in ("int UMSW49_Members1", "bool UMSW49_CheckMembers1", "bool UMSW49_PrepareWindow1", "void UMSW_Fields"):
    start = code.index(fn+"(")
    install(vm, code[start:code.index("\n}",start)+2])
vm.eval("""
let state=new Map(),bank=new Map(),panels=new Set(),children=new Map(),seq=0;
let gv_first,gv_second,gv_more=[],uwDataint1=[0,0],uwOwner=[0,1],fades=0;
const IntToString=String,Color=()=>1,StringToText=String,PlayerGroupAll=()=>1;
const c_invalidDialogControlId=-1,c_anchorCenter=1;
const c_maxPlayers=3,c_playerTypeUser=1,c_playerStatusActive=1;
const UMS_GetMappedPlayer=p=>3-p,PlayerType=()=>1,PlayerStatus=()=>1;
function DataTableValueExists(_,k){return state.has(k)}
function DataTableSetInt(_,k,v){state.set(k,v)}
function DataTableGetInt(_,k){return state.get(k)||0}
function DataTableSetBool(_,k,v){state.set(k,v)}
function DataTableGetBool(_,k){return !!state.get(k)}
function DataTableSetString(_,k,v){throw Error(v)}
function UMS_SaveInt(k,v){bank.set(k,v)}
function UMS_SaveString(k,v){bank.set(k,v)}
function UMS_LoadInt(k){return bank.get(k)||0}
function UMS_LoadBool(k){return !!bank.get(k)}
function DialogControlGetDialog(id){return children.get(id)}
function DialogCreate(){panels.add(++seq);return seq}
function DialogDestroy(id){
    if(!panels.delete(id))throw Error("double release");
    for(let [key,p] of children)if(p===id)children.delete(key);
}
function DialogSetImageVisible(){}
function DialogSetVisible(){}
function UMSX_Fade(id,group,duration,value){if(value!==60)throw Error("wrong opacity");fades++}
function UMSX_libNtve_gf_CreateDialogItemImage(p){children.set(++seq,p);return seq}
const UMSX_libNtve_gf_CreateDialogItemLabel=UMSX_libNtve_gf_CreateDialogItemImage;
const a="A1111111111111111", b="A2222222222222222", c="A3333333333333333_1";
const k="UW18_1_", mask=k+"int1children";
bank.set("probeSeats48",2);
state.set("UMS.ui.777.2Prop",8448);
if(UMSW55_Reusable("probe",777))throw Error("future style leaked into restored seat");
bank.set("probeu1Prop",8448);
if(!UMSW55_Reusable("probe",777))throw Error("matching style was rejected");
bank.set("UW18Count",1);bank.set(k+"owner",1);
for(let key of [a,b,c])bank.set(key+"UILive",true);
bank.set(mask,3);
for(let i=0;i<100;i++){
    if(!UMSW49_PrepareWindow1(false,true))throw Error("missing factory");
    const id=UMSW49_Window(1,a,b);
    if(!id||panels.size!==1||children.size!==3)throw Error("wrong early phase");
    UMSW_Fields(1,k,false);
    if(uwDataint1[1]!==id)throw Error("worker not rebound");
    UMSW_Fields(1,k,true);
    if(bank.get(mask)!==3)throw Error("wrong capture");
    UMSW49_PrepareWindow1(false,true);
    if(seq!==id+3)throw Error("duplicate creation");
    bank.set(mask,7);
    UMSW49_PrepareWindow1(false,true);
    if(panels.size!==1||children.size!==4||!children.has(gv_more[1]))throw Error("late child");
    bank.set(mask,3);
    if(i%2===0)UMSL47_DialogDestroy(UMSW49_Window(1,a,b));
}
bank.set("UW18Count",0);
UMSW49_PrepareWindow1(false,true);
if(panels.size||children.size||fades!==200)throw Error("leaked future window");
""")
print("PASS recreate window and ordered children, early/late/absent frames x100")

from ums_scenario.frontend.calls import tokens, pairs
from ums_scenario.verification.wait_windows import verify_wait_windows

hook = 'UMSX_Bind(18,TriggerCreate("UMSW49_PrepareWindow1"));'
prepare = 'UMSX_Bind(18,TriggerCreate("UMSX_Prepare"));'


def verify(text):
    stream = list(tokens(text))
    return verify_wait_windows(stream, pairs(stream), rows)


assert verify(code + hook + prepare) == 1
for source in (code + prepare + hook, code + prepare,
               code.replace("UMSL47_DialogDestroy(panel)", "Skip(panel)") + hook + prepare,
               code.replace('key+"int1children"', 'key+"int2children"') + hook + prepare):
    try:
        verify(source)
    except ValueError:
        continue
    raise AssertionError("accepted broken local window preparation")
print("PASS window hook order and factory integrity")
