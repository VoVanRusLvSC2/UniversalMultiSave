from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.verification.click_routes import verify_click_routes
from ums_scenario.verification.live_owners import verify_live_owners
source="""int gv_panel;
int gv_box;
trigger gt_checked;
void Set(int h){libNtve_gf_SetDialogItemChecked(h,true,PlayerGroupAll());}
void Build(bool run){if(run){
    DialogCreate(200,20,c_anchorCenter,0,0,false);
    gv_panel=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),100,20,c_anchorCenter,0,0,StringExternal("caption"),Color(100,100,100),false,0.0);
    libNtve_gf_CreateDialogItemCheckBox(DialogLastCreated(),30,30,c_anchorTop,0,0,StringToText(""),false);
    gv_box=DialogControlLastCreated();
}}
void Apply(){}
bool Checked(bool testConds,bool runActions){
    if(EventDialogControl()==gv_box){Reward();}
    return true;
}
void InitMap(){
    gt_checked=TriggerCreate("Checked");
    TriggerAddEventDialogControl(gt_checked,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeChecked);
}
"""
code,report=generate(source,[],[],expanded=True)

assert "Supported\tControl\tgv_box\t" in report
assert "Reward(" not in code and "Set(gv_box)" not in code
assert not index(code)["errors"]
rows=report.splitlines()
stream=list(tokens(code))
assert verify_live_owners(stream,pairs(stream),rows)==1

broken=list(tokens(code.replace("gv_box=UMSX_libNtve", "wrong=UMSX_libNtve", 1)))
try:
    verify_live_owners(broken,pairs(broken),rows)
except ValueError as exc:
    assert "stock control" in str(exc)
else:
    raise AssertionError("incorrect form owner passed")


def events(text):
    stream=list(tokens(text))
    assert verify_click_routes(stream,pairs(stream),rows)==1

events(source)
for changed in (source.replace("TypeChecked","TypeClick"),source.replace("()==gv_box","()==gv_wrong")):
    try:
        events(changed)
    except ValueError:
        pass
    else:
        raise AssertionError("incorrect event accepted")
for changed in (source.replace("void Apply(){}","void Apply(){Other(gv_box);}"),
                source.replace("TypeChecked","TypeClick"),
                source.replace("30,30","Width(),30"),
                source.replace("c_invalidDialogControlId","gv_box")):
    assert "Supported\tControl\tgv_box\t" not in generate(changed,[],[],expanded=True)[1]
print("PASS stock checkbox event routing, direct event, unknown call, dynamic constructor and wrong target")

from widget_vm48 import widget_vm, install
from ums_scenario.presentation import binding_key
vm=widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
key=binding_key("gv_panel","Dialog")
for name in ("UMSX_UI"+key,"UMSX_Retire"+key,"UMSF48_LiveOwner","UMSF48_SaveRaw","UMSF48_CheckRaw",
             "UMSF48_PrepareRaw","UMSF49_Decoration","UMS_AutoPrepareFields","UMSX_Prepare"):
    start=code.index(" "+name+"(")
    install(vm,code[code.rfind("\n",0,start)+1:code.index("\n}",start)+2].replace("string issue;",'string issue="";'))
install(vm,source[source.index("bool Checked"):source.index("void InitMap")])
vm.eval("""
let gv_panel=0,gv_box=0,clicked=0,rewards=0;
const c_invalidDialogControlId=0,c_invalidDialogId=0,c_anchorTop=1,c_maxPlayers=3;
const c_triggerControlTypeLabel=3,c_triggerControlTypeImage=2,c_triggerControlTypeCheckBox=4,c_triggerControlPropertyChecked=64;
const c_playerTypeUser=1,c_playerStatusActive=1,PlayerType=()=>1,PlayerStatus=()=>1;
const StringExternal=String, UMS_GetMappedPlayer=p=>3-p;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
const UMSX_BankKeyExists=(a,b,k)=>bank.has(k.slice(1));
const DialogControlGetType=id=>4,DataTableGetString=(_,k)=>table.get(k)||"";
const UMSX_DialogDestroy=DialogDestroy,EventDialogControl=()=>clicked;
const DialogControlGetPropertyAsBool=(id,prop,p)=>table.get(id+"."+p);
function Reward(){rewards++}
function UMS_RegisterControl(){}
function UMS_RegisterDialog(){}
function UMSX_BeginLayout(){}
function UMSX_EndLayout(){}
function UMS_AutoRefresh(){}
function UMSX_CheckStock47(){}
function DialogSetVisible(){}
function UMSX_libNtve_gf_CreateDialogItemLabel(id){return libNtve_gf_CreateDialogItemImage(id)}
function UMSX_libNtve_gf_CreateDialogItemCheckBox(id){
 if(pictures.size!==1)throw Error("wrong stacking");
 return libNtve_gf_CreateDialogItemImage(id)
}
function UMSX_Control(k,id,save){
 for(let p=1;p<3;p++)table.set(id+"."+(3-p),bank.get(k+"u"+p+"Prop64"));
}
const parent="@parent",child="@child";
for(let n=0;n<100;n++){
 bank.set(parent+"Life",2);bank.set(parent+"Live",true);
 bank.set(child+"Raw48",6);bank.set(child+"Seats48",7);
 for(let p=1;p<3;p++){
   const k=child+"u"+p;
   for(let [suffix,v] of Object.entries({Type:5,Flags:10,HasW:true,Prop:64,Prop64:p===1}))
     bank.set(k+suffix,v);
 }
 if(!UMSF49_Decoration(child,0,0,4,true))throw Error("false rejected");
 if(!UMSX_Prepare(false,true)||!UMSX_Prepare(false,true)||pictures.size!==2)throw Error(errors);
 if(table.get(gv_box+".1")!==false||table.get(gv_box+".2")!==true)throw Error("seat");
 Checked(true,true);if(rewards!==n)throw Error("old ID");
 clicked=gv_box;Checked(true,true);if(rewards!==n+1)throw Error("event");
 bank.delete(child+"u2Prop64");
 if(UMSF49_Decoration(child,0,0,4,true))throw Error("missing false accepted");
 bank.set(parent+"Life",1);bank.set(parent+"Live",false);bank.set(child+"Raw48",1);
 if(!UMSX_Prepare(false,true)||pictures.size||engine.size||gv_box)throw Error("future form");
}
""".replace("@parent",key).replace("@child",binding_key("gv_box","Control")))
print("PASS ordered form recreation and retirement x100 with remapped flags and click after ID reuse")
