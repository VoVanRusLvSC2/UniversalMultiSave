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
const c_triggerControlTypeProgressBar=8,c_triggerControlTypeEditBox=7,c_maxPlayers=3,IntToString=String;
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

# LastCreated refers to a window across a progress bar and per-seat setters,
# but a call that can advance the cursor invalidates the association.
panel = """
int[5] gv_window;
int[5] gv_progress;
int[5] gv_title;
void Build(int i){
    DialogCreate(800,600,c_anchorCenter,0,0,true);
    gv_window[i]=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeProgressBar);
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupSingle(i),true);
    gv_progress[i]=DialogControlLastCreated();
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupSingle(i),100,12);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupSingle(i),c_anchorCenter,0,0);
    libNtve_gf_SetDialogItemMinimumValue(DialogControlLastCreated(),0.0,PlayerGroupSingle(i));
    libNtve_gf_SetDialogItemMaximumValue(DialogControlLastCreated(),100.0,PlayerGroupSingle(i));
    libNtve_gf_SetDialogItemCurrentValue(DialogControlLastCreated(),20.0,PlayerGroupSingle(i));
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),50,50,c_anchorCenter,0,0,StringExternal("T"),Color(100,100,100),false,2.0);
    gv_title[i]=DialogControlLastCreated();
}
"""
def bound(text):
    return ["gv_title[]","gv_window[]",[0]] in index(text)["widgets"]["ownerIndices"]

assert bound(panel)
for altered in (panel.replace("20.0","Next()"), panel.replace("100,12","Next(),12"),
                panel.replace("PlayerGroupSingle(i)","PlayerGroupSingle(Next())"),
                panel.replace("    libNtve_gf_Create", "    i+=1; libNtve_gf_Create"),
                panel+"playergroup PlayerGroupSingle(int n){return null;}"):
    assert not bound(altered), altered
print("PASS per-seat progress setters preserve ownership only across stable expressions")

from ums_scenario.verification.live_owners import verify_live_owners

def audit_meter(code, report):
    stream = list(tokens(code))
    return verify_live_owners(stream,pairs(stream),report.splitlines())

code,report = generate(panel,[],[],expanded=True)
assert "Supported\tControl\tgv_progress[i0]" in report
assert audit_meter(code,report)==2
for invalid in (panel.replace("20.0","Next()"),
                panel.replace("20.0,PlayerGroupSingle(i)", "20.0,PlayerGroupSingle(2)"),
                panel.replace("libNtve_gf_SetDialogItemMaximumValue", "Other"),
                panel + "void Other(){Unknown(gv_progress[2]);}"):
    assert not index(invalid)["widgets"]["seatMeters"] or "Unknown" in invalid
    assert "Supported\tControl\tgv_progress[i0]" not in generate(invalid,[],[],expanded=True)[1]
for broken in (code.replace("UMSF50_Meter(k,0,0", "UMSF49_GraphControl(k,0,0"),
               code.replace("UMSF50_Meter(k,gv_progress", "UMSF49_GraphControl(k,gv_progress"),
               code.replace('UMS_LoadReal(k+"Prop8")>', 'UMS_LoadReal(k+"Prop4")>')):
    assert broken!=code
    try:
        audit_meter(broken,report)
    except ValueError:
        continue
    raise AssertionError("Skipped range check")
print("PASS indexed progress bars reject incomplete or misdirected writes and missing range checks")

meter_source="""int gv_win;
int[9] gv_item;
int gv_meter;
int gv_label;
void Build(int i){
    DialogCreate(200,20,c_anchorCenter,0,0,false);
    gv_win=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),100,20,c_anchorCenter,0,0,StringToText("Shop"),Color(100,100,100),false,0.0);
    gv_item[i]=DialogControlLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeProgressBar);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),300,25);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorBottomLeft,200,50);
    libNtve_gf_SetDialogItemMinimumValue(DialogControlLastCreated(),0.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemMaximumValue(DialogControlLastCreated(),100.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemCurrentValue(DialogControlLastCreated(),0.0,PlayerGroupAll());
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),false);
    gv_meter=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),100,20,c_anchorCenter,0,0,StringToText("Name"),Color(100,100,100),false,0.0);
    gv_label=DialogControlLastCreated();
}
void Show(int p,fixed value){
    DialogControlSetVisible(gv_meter,PlayerGroupSingle(p),true);
    libNtve_gf_SetDialogItemCurrentValue(gv_meter,value,PlayerGroupSingle(p));
}
"""

def verify_projection(code,report):
    stream=list(tokens(code))
    verify_live_owners(stream,pairs(stream),report.splitlines())


for flag in ("true","false"):
    text=meter_source.replace("PlayerGroupAll(),false", "PlayerGroupAll(),"+flag)
    code,report=generate(text,[],[],expanded=True)
    verify_worker(code)
    verify_projection(code,report)
    assert "Supported\tControl\tgv_meter" in report
    assert "SplitChild48\tControl\tgv_meter\tgv_win" in report
    assert "BuilderControl49\tControl\tgv_meter\tgv_win\tc_triggerControlTypeProgressBar\tRaw48" in report
for bad in (text.replace("PlayerGroupAll(),false","PlayerGroupSingle(2),false"),
            text.replace("PlayerGroupAll(),false","PlayerGroupAll(),Opaque()"),
            text.replace("libNtve_gf_SetDialogItemMaximumValue","Opaque"),
            text.replace("gv_meter=DialogControlLastCreated();","Wait(1,c_timeGame);gv_meter=DialogControlLastCreated();"),
            text+"void Change(){Unknown(gv_meter);}"):
    assert bad!=text
    assert "Supported\tControl\tgv_meter" not in generate(bad,[],[],expanded=True)[1]
for script,review in (
        (code,report.replace("libNtve_gf_SetDialogItemMaximumValue","Other")),
        (code.replace("UMSF49_Built(k,0,0,c_triggerControlTypeProgressBar,true,true)","true"),report),
        (code.replace("UMSF49_Built(k,gv_meter,gv_win","UMSF49_Built(k,gv_label,gv_win"),report)):
    assert script!=code or review!=report
    try:
        verify_projection(script,review)
    except ValueError:
        continue
    raise AssertionError("Undetected projected meter tampering")
print("PASS projected scalar meter, initial visibility, later seat writes and mandatory packed checks")

shared = """int gv_window;
int[17] gv_progress;
fixed[17] gv_minimum;
fixed[17] gv_maximum;
fixed[17] gv_value;
void InitGlobals(){
    int init_i;
    gv_window=c_invalidDialogId;
    for(init_i=0;init_i<=16;init_i+=1){gv_progress[init_i]=c_invalidDialogControlId;}
}
void Build(){
    int i;
    playergroup group;
    DialogCreate(800,600,c_anchorCenter,0,0,true);
    gv_window=DialogLastCreated();
    group=PlayerGroupActive();
    i=-1;
    while(true){
        i=PlayerGroupNextPlayer(group,i);
        if(i<0){break;}
        DialogControlCreate(DialogLastCreated(),c_triggerControlTypeProgressBar);
        DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),false);
        DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupSingle(i),true);
        gv_progress[i]=DialogControlLastCreated();
        DialogControlSetSize(DialogControlLastCreated(),PlayerGroupSingle(i),100,12);
        DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupSingle(i),c_anchorCenter,0,0);
        libNtve_gf_SetDialogItemMinimumValue(DialogControlLastCreated(),gv_minimum[i],PlayerGroupSingle(i));
        libNtve_gf_SetDialogItemMaximumValue(DialogControlLastCreated(),gv_maximum[i],PlayerGroupSingle(i));
        libNtve_gf_SetDialogItemCurrentValue(DialogControlLastCreated(),gv_value[i],PlayerGroupSingle(i));
        libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),50,50,c_anchorCenter,0,0,StringExternal("T"),Color(100,100,100),false,2.0);
    }
}
"""
code,report=generate(shared,[],[],expanded=True)
verify_worker(code)
verify_projection(code,report)
stream=list(tokens(code))
verify(stream,pairs(stream),report.splitlines())
assert "Supported\tControl\tgv_progress[i0]" in report
assert "BuilderControl49\tControl\tgv_progress[i0]\tgv_window\tc_triggerControlTypeProgressBar\tRaw48" in report
for before,after in (
        ("Single(i),true","Single(2),true"),
        ("All(),false","All(),true"),
        ("gv_value[i]","gv_value[j]"),
        ("gv_value[i]","gv_value[Other()]"),
        ("i<0","i<1"),
        ("gv_progress[i]=","i+=1;gv_progress[i]="),
        ("gv_progress[i]=","Wait(1.0,c_timeGame);gv_progress[i]="),
        ("gv_maximum[i]","Next()"),
        ("gv_minimum[i],PlayerGroupSingle(i)","gv_minimum[i],PlayerGroupSingle(2)"),
        ("PlayerGroupActive()","OtherGroup()"),
        ("DialogControlSetSize(","Unknown(gv_progress[i]);DialogControlSetSize(")):
    invalid=shared.replace(before,after)
    assert invalid!=shared
    assert "Supported\tControl\tgv_progress[i0]" not in generate(invalid,[],[],expanded=True)[1],after
print("PASS shared window meters require a stable player, exclusive visibility and matching value indices")
