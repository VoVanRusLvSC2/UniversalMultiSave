"""An apparently successful setter is not proof after another UI pass."""
import sys
import xml.etree.ElementTree as ET
from pathlib import Path
import quickjs
from widget_vm48 import install
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.templates import galaxy
from ums_scenario.parser.lexer import tokens, pairs
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_dialog_routes import verify_stock_panels

source="""struct Menu { int[4] box; int[4] check; };
Menu gv_ui;
void Build(){
    DialogCreate(200,100,c_anchorLeft,0,-50,true);
    gv_ui.box[1]=DialogLastCreated();
    libNtve_gf_CreateDialogItemCheckBox(DialogLastCreated(),30,30,c_anchorTopLeft,30,95,StringToText(""),true);
    gv_ui.check[1]=DialogControlLastCreated();
}
void Close(int i){DialogDestroy(gv_ui.box[i]);}
"""
state=scan_scripts(ET.fromstring("<TriggerData/>"),"",{"menu":source})
code,report=generate("",[],[],expanded=True,scripts=state)
def audit(body):
    stream=list(tokens(body))
    assert verify_stock_panels(stream,pairs(stream),report.splitlines())==1,report
audit(code)
for edit in ("UMSL48_OwnedReadback(k,gv_ui.check[1],", "UMSL47_ChildLive(gv_ui.check[1],gv_ui.box[1])"):
    try:
        audit(code.replace(edit,"true"))
    except ValueError:
        continue
    raise AssertionError(edit)

vm=quickjs.Context()
install(vm,galaxy("OwnedReadback48"))
install(vm,galaxy("StockPosition"))
vm.eval("""
let c_triggerControlTypePanel=6,c_maxPlayers=5,c_triggerControlTypeCheckBox=4,c_triggerControlPropertyChecked=22;
let c_playerTypeUser=1,c_playerStatusActive=1;
let bank={Slot47:2,UILive:true,Seats48:11,u1Type:5,u3Type:5,u1Flags:15,u3Flags:10,
          u1Prop:64,u3Prop:64,u1Prop64:true,u3Prop64:false};
let flags={1:10,2:15},checked={1:false,2:true},error="",reads=0;
const IntToString=String, UMS_LoadInt=k=>bank[k]||0, UMS_LoadBool=k=>!!bank[k];
const DataTableSetString=(_,k,v)=>error=v;
const UMS_GetMappedPlayer=p=>p===3?1:2,PlayerType=()=>1,PlayerStatus=()=>1;
const UMSX_StandardControl=id=>{reads++;return true},DialogControlGetType=()=>4;
const UMSX_UIFlags=(_,q)=>flags[q],DialogControlGetPropertyAsBool=(_,k,q)=>checked[q];
function test(id,bound,expected){
    error="";
    if(UMSL48_OwnedReadback("",id,bound)&&id>0)UMSX_CheckStock47("",id);
    if((!expected&&error)||!error.includes(expected))throw Error(expected+" / "+error);
}
test(7,false,"ownership");
if(reads)throw Error("getter on reused handle");
for(let n=0;n<100;n++){
    test(n+1,true,"");
    checked[1]=true;test(n+1,true,"P3 mapped P1 mismatch: checked expected 0 got 1");checked[1]=false;
    flags[2]=11;test(n+1,true,"P1 mapped P2 mismatch: enabled expected 1 got 0");
    flags[2]=14;test(n+1,true,"P1 mapped P2 mismatch: visibility expected 1 got 0");flags[2]=15;
    bank.u3Type=0;test(n+1,true,"P3 mismatch: type");bank.u3Type=5;
}
for(let extra of [{Raw48:6},{Child:2}]){
    let before=bank;
    bank={...bank,...extra,Slot47:0};
    error="";UMSX_CheckStock47("",7);if(error)throw Error(error);
    flags[1]=15;UMSX_CheckStock47("",7);if(!error.includes("P3"))throw Error("late write");
    flags[1]=10;bank=before;
}
bank.Seats48=0;test(7,true,"roster");
bank.Slot47=1;bank.UILive=false;
test(0,false,"");test(7,true,"ownership");
""")
print("PASS owned UI readback x100, mapped flags, checked state, stale IDs, lost seats and packed guards")
