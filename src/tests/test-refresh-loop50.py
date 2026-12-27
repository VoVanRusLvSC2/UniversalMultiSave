"""Preserve static setup when a final player loop only updates journaled properties."""
from pathlib import Path
import sys
import quickjs
from widget_vm48 import install, install_meter_range
from ums_scenario.templates import galaxy
from ums_scenario.parser.lexer import tokens, pairs
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_dialog_routes import verify_stock_panels
from ums_scenario.compiler.dialogs import project_families
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index


source = """
int gv_panel;
int gv_meter;
int gv_label;
int[17] gv_score;

void Refresh(int seat){
    fixed amount;
    if(PlayerStatus(seat)==c_playerStatusActive){
        amount=gv_score[seat]*1.0;
        libNtve_gf_SetDialogItemCurrentValue(gv_meter,amount,PlayerGroupSingle(seat));
        libNtve_gf_SetDialogItemTooltip(gv_meter,StringExternal("Info"),PlayerGroupSingle(seat));
        libNtve_gf_SetDialogItemText(gv_label,IntToText(gv_score[seat]),PlayerGroupSingle(seat));
    }
}

bool Build(bool check,bool run){
    int i;
    DialogCreate(200,100,c_anchorCenter,0,0,true);
    gv_panel=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeProgressBar);
    libNtve_gf_SetDialogItemTintColor(DialogControlLastCreated(),Color(20*100/255,50,0),PlayerGroupAll());
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),170,40);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,20,20);
    libNtve_gf_SetDialogItemMinimumValue(DialogControlLastCreated(),0.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemMaximumValue(DialogControlLastCreated(),100.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemCurrentValue(DialogControlLastCreated(),0.0,PlayerGroupAll());
    gv_meter=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),200,50,c_anchorTop,0,0,StringExternal("Caption"),ColorWithAlpha(0,0,0,0),false,2.0);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Title",PlayerGroupAll());
    libNtve_gf_SetDialogItemRenderPriority(DialogControlLastCreated(),520,PlayerGroupAll());
    gv_label=DialogControlLastCreated();
    i=1;
    for(;i<=15;i+=1){
        Refresh(i);
    }
    return true;
}
"""

dialogs,children,_=project_families(source)
body=dialogs["gv_panel"]
assert body.index("TintColor")<body.index("gv_meter")<body.index("RenderPriority")<body.index("gv_label")
assert "Refresh(" not in body and "gv_score" not in body
assert set(children)=={"gv_meter","gv_label"}
for child,setting in (("gv_meter","TintColor"),("gv_label","RenderPriority")):
    assert setting in children[child][1]
code,report=generate(source,(),(),expanded=True)
assert "Refresh(i)" not in code and not index(code)["errors"]
assert "TintColor(" in code and "RenderPriority(" in code
print("PASS static meter and caption recreated without rerunning the player update")

for before,after in (
    ("amount=gv_score[seat]*1.0;", "gv_score[seat]=10;"),
    ("amount=gv_score[seat]*1.0;", "gv_score[seat]+=1;"),
    ("amount=gv_score[seat]*1.0;", "Unknown();"),
    ("IntToText(gv_score[seat])","IntToText(DialogControlLastCreated())"),
    ("PlayerGroupSingle(seat)", "PlayerGroupSingle(2)"),
    ("Refresh(i);", "Refresh(i); DialogControlDestroy(gv_label);"),
    ("Refresh(i);", "Refresh(Unknown());"),
    ("i+=1","gv_label+=1"),
    ("i<=15","i<=Unknown()"),
):
    assert before in source
    _,children,_=project_families(source.replace(before,after))
    assert "gv_label" not in children,before
assert "gv_label" not in project_families(source,include_names=["Refresh"])[1]
print("PASS foreign calls, state writes, cursor reads and mismatched seats remain unproven")

stream=list(tokens(code))
assert verify_stock_panels(stream,pairs(stream),report.splitlines())==2
for field in ("MinValue","MaxValue","Value"):
    altered=code.replace("c_triggerControlProperty"+field+",q)", "c_triggerControlProperty"+field+",p)")
    assert altered!=code
    stream=list(tokens(altered))
    try:
        verify_stock_panels(stream,pairs(stream),report.splitlines())
    except ValueError as exc:
        assert "stock control readback" in str(exc)
    else:
        raise AssertionError(field)

vm=quickjs.Context()
install(vm,galaxy("StockPosition"))
vm.eval("""
const c_triggerControlTypePanel=6,c_triggerControlTypeCheckBox=4,c_triggerControlTypeButton=5;
const c_triggerControlTypeProgressBar=8,c_triggerControlTypeSlider=9;
const c_triggerControlPropertyMinValue=2,c_triggerControlPropertyMaxValue=4,c_triggerControlPropertyValue=8;
const c_maxPlayers=4,c_playerTypeUser=1,c_playerStatusActive=1,IntToString=String;
let standard=true,kind=8,issue="",reads=0;
const bank={Child:2,Seats48:3,u1Type:9,u1Flags:15,u1Prop:14,u1Prop2:-5,u1Prop4:10,u1Prop8:0};
const values={2:-5,4:10,8:0};
const UMS_LoadInt=k=>bank[k]||0,UMS_LoadReal=UMS_LoadInt;
const UMS_GetMappedPlayer=p=>p===1?3:0,PlayerType=()=>1,PlayerStatus=()=>1;
const DataTableSetString=(_,k,v)=>issue=v,UMSX_UIFlags=()=>15;
const UMSX_StandardControl=()=>standard,DialogControlGetType=()=>kind;
function DialogControlGetPropertyAsFixed(id,bit,q){
    if(q!==3 || !standard || ![8,9].includes(kind) || !(bank.u1Prop&bit))throw Error("unsafe getter");
    reads++;
    return values[bit];
}
function check(expected){
    issue="";
    UMSX_CheckStock47("",41);
    if(expected ? !issue.includes("saved P1 mapped P3 mismatch: "+expected) : issue)throw Error(expected+" / "+issue);
}
for(let n=0;n<100;n++){
    kind=8+n%2;bank.u1Type=kind+1;
    bank.u1Prop=14;check("");
    for(let [bit,label] of [[2,"minimum"],[4,"maximum"],[8,"current value"]]){
        values[bit]+=1;check(label);values[bit]-=1;check("");
    }
    bank.u1Prop=8;check("");
}
let count=reads;
standard=false;check("");
standard=true;kind=5;bank.u1Type=6;check("");
if(reads!==count || count===0)throw Error("getter coverage");
""")
print("PASS 100 deferred range checks, seat remapping, late writes, XML and wrong-kind guards")

from ums_scenario.compiler.displaced import Handoffs

def script(sample):
    return galaxy("RetainDialog")+"\n"+sample+"""
trigger gt_Start;
void InitGlobals(){
    gv_panel=c_invalidDialogId;
    gv_meter=c_invalidDialogControlId;
    gv_label=c_invalidDialogControlId;
}
void InitMap(){InitGlobals();gt_Start=TriggerCreate("Build");TriggerAddEventTimePeriodic(gt_Start,2.0,c_timeGame);}
void Reset(){UMSL47_HideDialog(gv_panel);}
"""
from ums_scenario.verification import builder_surfaces,registered_controls
s=script(source).replace('    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeProgressBar);','''    i=1;
    for(;i<=14;i+=1){
        DialogSetVisible(DialogLastCreated(),PlayerGroupSingle(i),true);
    }
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeProgressBar);''')
def build(s, history=True):
    h=Handoffs(s) if history else None
    code,report=generate(s,("gv_panel",),("gv_meter","gv_label"),expanded=True,handoffs=h)
    return (h.apply() if h else s)+"\n"+code,report

def verify(src,log):
    ts=list(tokens(src))
    for module in (builder_surfaces,registered_controls):
        module.verify(ts,pairs(ts),log.splitlines())

packed,log=build(s)
assert not index(packed)["errors"]

assert "Supported\tControl\tgv_meter\tRetained progress range." in log
assert "Supported\tDialog\tgv_panel\tRetained family history." in log
assert "Refresh(i)" not in packed[packed.index("void UMSX_UI"):]
verify(packed,log)
from ums_scenario.presentation import index_table_names
verify(index_table_names(packed),log)
from ums_scenario.presentation import observed_adapter
def check_installed(src):
    stream = list(tokens(src))
    builder_surfaces.verify(stream, pairs(stream), log.splitlines(), packed_script=True)

installed = observed_adapter(packed)
check_installed(installed)
for bad in (packed, installed.replace("UMSX_DialogControlSetSize(", "DialogControlSetSize("),
            installed.replace("UMSX_libNtve_gf_SetDialogItemTintColor(", "SetUnknown("),
            installed.replace("20*100/255", "30*100/255"),
            installed.replace('"Title"', '"Other"')):
    assert bad != installed
    try:
        check_installed(bad)
    except ValueError:
        pass
    else:
        raise AssertionError("unobserved or changed constructor")
print("PASS installed meter observers are complete and preserve all constructor operands")
partial=build(s,False)
assert "Partial\tControl\tgv_meter\tMeter properties checked." in partial[1]
verify(*partial)
for a,b in (("100.0,PlayerGroupAll()", "100.0,PlayerGroupSingle(i)"),
            ("    gv_meter=DialogControlLastCreated();","    gv_meter=DialogControlLastCreated(); Store(gv_meter);"),
            ("    gv_meter=DialogControlLastCreated();","    Wait(0.1,c_timeGame);gv_meter=DialogControlLastCreated();"),
            ("20*100/255","Other()"),
            ("Refresh(i);","Refresh(i);Other();"),
            ("gv_label=DialogControlLastCreated();","gv_label=DialogControlLastCreated();Escape(DialogControlLastCreated());"),
            ("PlayerGroupSingle(i),true","PlayerGroupSingle(i),Unknown()")):
    assert a in s
    assert "Supported\tControl\tgv_meter\t" not in build(s.replace(a,b))[1],a
for target in ("phase==1,true","UMSF50_MeterRange(address","gv_meter,gv_label"):
    assert target in packed+log
    try:
        verify(packed.replace(target,"broken"),log.replace(target,"broken"))
    except ValueError:
        pass
    else:
        raise AssertionError(target)
print("PASS retained bars and labels, journal-only updates, mandatory owner history and packed checks")

install_meter_range(vm)
vm.eval("""
for(let i=0;i<100;i++){
    bank.u1Prop=14|524288;
    bank.u1Prop8=i%11;
    if(!UMSF50_MeterRange("",8,true,true))throw Error("good record");
    bank.u1Prop8=11;
    if(UMSF50_MeterRange("",8,false,true))throw Error("future progress");
    bank.u1Prop8=0;
    bank.u1Prop=14;
    if(UMSF50_MeterRange("",8,true,true))throw Error("lost tint");
    if(!UMSF50_MeterRange("",8,true,false))throw Error("other bar requires tint");
}
""")
print("PASS generation range and required color mask x100")
