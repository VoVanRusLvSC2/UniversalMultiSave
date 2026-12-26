"""Run the mod property writer and reader without an initial setter journal."""
from pathlib import Path
import quickjs
from widget_vm48 import install

vm=quickjs.Context()
source=Path("mod/tracked/ControlProperties.galaxy").read_text("utf-8-sig")
body=source[source.index("void UMSX_Properties("):source.index("int UMSX_UIFlags(")]
raw=Path("mod/tracked/DialogControls.galaxy").read_text("utf-8-sig")
install(vm,raw[raw.index("void UMSX_RawGeometry("):raw.index("int UMSX_DialogControlCreate(")])
install(vm,body.replace("playergroup pg","int pg"))
vm.eval("""
let state=false,standard=true,reads=0,wrong=0;
const table=new Map(),bank=new Map();
const c_maxPlayers=2,c_triggerControlTypeImage=3,c_playerTypeUser=1,c_playerStatusActive=1;
const PlayerType=()=>1,PlayerStatus=()=>1,IntToString=String;
const DataTableSetInt=(_,k,v)=>table.set(k,v),DataTableSetBool=DataTableSetInt,DataTableSetString=DataTableSetInt;
const DialogControlGetWidth=()=>20,DialogControlGetHeight=()=>20,UMSX_LayoutKey=()=>"pos";
const DialogControlGetRelativeControl=()=>0,UMSX_LayoutParent=()=>{},DialogControlGetAnchor=()=>1;
const DialogControlGetOffsetX=()=>0,DialogControlGetOffsetY=()=>0,DialogControlIsFullDialog=()=>false;
const c_triggerControlTypeCheckBox=4,c_triggerControlTypeEditBox=5,c_triggerControlTypeSlider=101,c_triggerControlTypeProgressBar=102,c_triggerControlPropertyChecked=1;
const UMSX_StandardControl=()=>standard,DialogControlGetType=()=>4;
const UMS_SaveInt=(k,v)=>bank.set(k,v),UMS_SaveBool=UMS_SaveInt;
const UMS_LoadInt=k=>bank.get(k)||0,UMS_LoadBool=k=>bank.get(k);
const DataTableValueExists=(_,k)=>table.has(k),DataTableGetInt=(_,k)=>table.get(k);
const DialogControlGetPropertyAsBool=(id,prop,p)=>{reads++;return state};
const UMSX_DialogControlSetPropertyAsBool=(id,prop,pg,v)=>{state=v};
const BoolToInt=Number,UMSX_Mismatch=(k,p,name,a,b)=>{if(a!==b)wrong++};
for(let i=0;i<100;i++){
    bank.clear();
    const before=i%2===0;
    table.clear();
    state=!before;
    UMSX_RawGeometry(1);
    state=before;
    UMSX_Properties("k","UMS.ui.1.1",1,1,1,true);
    if(bank.get("kProp")!==64 || bank.get("kProp64")!==before)throw Error("missing default");
    state=!before;
    UMSX_Properties("k","m",2,1,1,false);
    if(state!==before || wrong)throw Error("bad rollback");
    state=!state;
    if(state===before)throw Error("lost toggle");
}
bank.clear();table.clear();standard=false;UMSX_RawGeometry(1);
UMSX_Properties("k","UMS.ui.1.1",1,1,1,true);
if(bank.size || reads!==300)throw Error("unsafe XML read");
""")
print("PASS raw checkbox toggle, handle change, false default and XML exclusion x100")
