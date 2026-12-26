from ums_scenario.frontend.recovery_ast import index
source="""int gv_ui;
int gv_meter;
void Init(){
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    gv_ui=DialogLastCreated();
    DialogControlCreate(gv_ui,c_triggerControlTypeProgressBar);
    gv_meter=DialogControlLastCreated();
    libNtve_gf_SetDialogItemMinimumValue(gv_meter,0.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemMaximumValue(gv_meter,100.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemCurrentValue(gv_meter,42.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemFillColor(gv_meter,Color(10,20,30),PlayerGroupAll());
}
"""
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import verify_worker

def claims(text):
    return index(text)["widgets"]["rawControls"]

assert claims(source)[0][1]=="c_triggerControlTypeProgressBar"
assert claims(source.replace("42.0","gv_data[0].lv_value"))
for invalid in ("Choose()", "gv_data[Next()]", "gv_data[i+Next()]"):
    assert not claims(source.replace("42.0",invalid))
assert not claims(source.replace("Color(10","Color(Next()"))
assert not claims(source.replace("Color(10","CustomColor(10"))
code,report=generate(source,[],[],expanded=True)
verify_worker(code)
assert "ChildRebind\tControl\tgv_meter" in report
assert "UMSF48_CheckChildBinding(k,gv_meter,gv_ui)" in code
print("PASS progress owner, typed rebind and rejection of dynamic cursor side effects")

from ums_scenario.verification.registered_controls import verify
from ums_scenario.parser.lexer import tokens,pairs
import quickjs
from widget_vm48 import install
from ums_scenario.templates import galaxy

geometry="""    DialogControlSetPosition(gv_meter,PlayerGroupAll(),c_anchorTop,0,0);
    DialogControlSetSize(gv_meter,PlayerGroupAll(),200,20);
"""
full=source.replace("    libNtve_gf_SetDialogItemMinimum",geometry+"    libNtve_gf_SetDialogItemMinimum")
code,report=generate(full,[],[],expanded=True)
verify_worker(code)
assert "Supported\tControl\tgv_meter" in report
stream=list(tokens(code))
verify(stream,pairs(stream),report.splitlines())
for bad in (full.replace("PlayerGroupAll());\n}", "PlayerGroupSingle(2));\n}"),
            full.replace("    libNtve_gf_SetDialogItemFillColor", "    Wait(1.0,c_timeGame);\n    libNtve_gf_SetDialogItemFillColor"),
            full.replace("    libNtve_gf_SetDialogItemFillColor", "    Unknown(gv_meter);\n    libNtve_gf_SetDialogItemFillColor")):
    assert bad!=full
    assert "Supported\tControl\tgv_meter" not in generate(bad,[],[],expanded=True)[1],bad

vm=quickjs.Context()
install(vm,galaxy("GraphControl49"))
assert vm.eval("""
const c_triggerControlTypeProgressBar=8,c_maxPlayers=3,IntToString=String;
let row={Child:2,Seats48:7},checks=0;
function UMS_LoadInt(k){return row[k]||0}
const UMS_LoadReal=UMS_LoadInt;
function DataTableSetString(_,k,message){if(!message.includes("u2"))throw Error(message)}
UMSF49_SeatRecord=()=>{checks++;return true};
for(let i=1;i<=2;i++){
    const k="u"+i+"Prop";
    row[k]=14;row[k+2]=-1;row[k+4]=5;row[k+8]=0;
}
const check=()=>UMSF49_Built("",0,0,8,true,false);
if(!check())throw Error("valid");
for(const [key,value] of [["u2Prop",6],["u2Prop4",-2],["u2Prop8",6],["u2Prop8",-2]]){
    const original=row[key];row[key]=value;
    if(check())throw Error("corrupt "+key);
    row[key]=original;
}
checks===1 && check()
""")
print("PASS scalar progress coverage, incomplete baseline, foreign writers and invalid seat ranges")
