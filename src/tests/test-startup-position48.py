"""Private panels need complete seat records, even when default offsets are zero."""
import sys
from pathlib import Path
import quickjs
from widget_vm48 import install
from ums_scenario.templates import galaxy
from ums_scenario.parser.lexer import tokens, pairs
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_dialog_routes import verify_stock_panels
from ums_scenario.fields import generate
source="""trigger gt_Show;
int gv_ui;
bool Show(bool testConds,bool runActions){
    if(!runActions){return true;}
    DialogControlHookupStandard(c_triggerControlTypePanel,"UI/Body");
    gv_ui=DialogControlLastCreated();
    DialogControlSetPosition(gv_ui,PlayerGroupAll(),c_anchorTop,0,50);
    return true;
}
void Register(){
    gt_Show=TriggerCreate("Show");
    TriggerAddEventMapInit(gt_Show);
}
void InitMap(){Register();}
"""
code,report=generate(source,[],[],expanded=True)

assert "Supported\tControl\tgv_ui" in report
assert "StartupPosition48\tControl\tgv_ui" in report

# Multiple startup handlers share a file-wide index. A write to a sibling
# must invalidate only that plan. A duplicate path or reset is file-wide.
from ums_scenario.frontend.recovery_ast import index

def positions(program):
    return {entry[0] for entry in index(program)["widgets"]["startupPositions"]}

first = source.split("void InitMap")[0]
second = first.replace("Show", "Other").replace("Register", "Attach").replace("gv_ui", "gv_ui2").replace("UI/Body", "UI/Other")
combined = first + second + "void InitMap(){Register();Attach();}"
assert positions(combined) == {"gv_ui", "gv_ui2"}
assert positions(combined+"void Change(){gv_ui2=42;}") == {"gv_ui"}
assert not positions(combined.replace("UI/Other", "ui/body"))
assert not positions(combined+"void Reset(){DialogDestroyAll();}")
record = combined.replace("int gv_ui2;", "struct Panel { int part; }; Panel gv_record;").replace("gv_ui2", "gv_record.part")
assert positions(record) == {"gv_ui", "gv_record.part"}
assert positions(record+"void Escape(){Use(gv_record);}") == {"gv_ui"}

def check(body):
    stream=list(tokens(body))
    return verify_stock_panels(stream,pairs(stream),report.splitlines())

assert check(code)==1
anchor = "void MoveOther(int other){DialogControlSetPositionRelative(other,PlayerGroupAll(),c_anchorTop,gv_ui,c_anchorTop,0,0);}"
anchored, details = generate(source + anchor, [], [], expanded=True)
assert "StartupPosition48\tControl\tgv_ui" in details
stream = list(tokens(anchored))
assert verify_stock_panels(stream, pairs(stream), details.splitlines()) == 1
for phase in range(3):
    args=f'gv_ui,"UI/Body",{phase}'
    try:
        check(code.replace(args,args.replace("Body","Other")))
    except ValueError as exc:
        assert "startup panel guard" in str(exc)
    else:
        raise AssertionError(phase)
for change in (
    source + anchor.replace("(other,", "(gv_ui,"),
    source + anchor.replace("Relative(", "RelativeCustom("),
    source + anchor.replace(",0,0);", ",0);"),
    source.replace("Register();","Register();Register();"),
    source.replace("return true;\n}", "Other(DialogControlLastCreated());return true;\n}"),
    source+'void Move(){gv_ui=42;}',
    source+'void Alias(){DialogControlHookupStandard(c_triggerControlTypePanel,"ui/body");}',
    source+'void Toggle(){DialogControlSetVisible(gv_ui,PlayerGroupAll(),false);}',
    source+'void Other(){DialogDestroyAll();}',
    source.replace('"UI/Body"','Layout()'),
):
    _,bad=generate(change,[],[],expanded=True)
    assert "StartupPosition48\t" not in bad,change

from check_dialog_routes import verify_external_layouts
idle = source.replace("DialogControlSetPosition(gv_ui,PlayerGroupAll(),c_anchorTop,0,50);", "")
hook, audit = generate(idle, [], [], expanded=True)
assert "PassiveLayout49\tc_triggerControlTypePanel\tgv_ui" in audit, audit
stream = list(tokens(hook))
verify_external_layouts(stream, pairs(stream), audit.splitlines())
for extra in ("Use(gv_ui);", "DialogControlSetSize(gv_ui,PlayerGroupAll(),1,1);",
              "DialogControlDestroy(gv_ui);", "DialogControlSetVisible(gv_ui,PlayerGroupAll(),false);"):
    _, bad = generate(idle + "void Change(){" + extra + "}", [], [], expanded=True)
    assert "PassiveLayout49\t" not in bad and "StartupPosition48\t" not in bad, extra

wrapped=source.replace("void InitMap(){Register();}", """void Reset(){gv_ui=c_invalidDialogControlId;}
void Boot(){Reset();Register();}
void InitMap(){Boot();}""")
for calls,ok in (("Reset();Register();",True),("Register();Reset();",False),("Reset();Reset();Register();",False)):
    _,rows=generate(wrapped.replace("Reset();Register();",calls),[],[],expanded=True)
    assert ("StartupPosition48\t" in rows)==ok,rows

vm=quickjs.Context()
install(vm,galaxy("StartupPosition48"))
install(vm,galaxy("StockPosition"))
vm.eval("""
let c_maxPlayers=5,c_triggerControlTypePanel=6,c_playerTypeUser=1,c_playerStatusActive=1;
globalThis.c_triggerControlTypeButton=12;
let bag={}, bank={}, kind=6, x=10;
const IntToString=String,StringToInt=v=>parseInt(v)||0,StringWord=(s,i)=>s.split(" ")[i-1]||"";
const PlayerType=p=>1,PlayerStatus=p=>p===2?0:1,DialogControlGetType=()=>kind;
const UMS_LoadInt=k=>bank[k]||0,UMS_SaveInt=(k,v)=>bank[k]=v;
const UMS_LoadBool=k=>!!bank[k],UMS_LoadString=k=>bank[k]||"";
const DataTableGetString=(_,k)=>bag[k],DataTableSetString=(_,k,v)=>bag[k]=v;
const DataTableValueExists=(_,k)=>k in bag,UMS_GetMappedPlayer=p=>p===3?4:p===4?3:p;
const DialogControlIsFullDialog=(_,p)=>p===3,UMSX_StandardControl=()=>false;
function UMSX_LayoutKey(id,p){return id+"-"+p;}
const DialogControlGetRelativeControl=()=>0, DialogControlGetAnchor=()=>0;
const DialogControlGetOffsetX=(_,p)=>p===4?x:0,DialogControlGetOffsetY=()=>-20;
function expect(v,msg){if(!v)throw Error(msg)}
function test(phase,id=44){return UMSF48_PanelState("A",id,"UI/Body",phase)}
bag["UMS.xml.44"]="UI/Body";
for(let i=0;i<100;i++){
    bank={ALive:true,ASeats48:27,Au1Type:7,Au3Type:7,Au4Type:7,
          Au1full:1,Au3full:1,Au4full:2,Au1pos:"0 0 0 -20",Au3pos:"0 0 10 -20"};
    expect(test(0)&&bank.APanel48===27,"roster");
    expect(test(1,0)&&test(2),"rebind");
    x=10;bag["UMS.VerifyError"]="";
    UMSX_CheckStock47("A",44);
    expect(!bag["UMS.VerifyError"],"mapped seats");
    x=11;UMSX_CheckStock47("A",44);
    expect(bag["UMS.VerifyError"].includes("P4"),"wrong offset");
}
for(let [k,v] of Object.entries({APanel48:0,ASeats48:11,Au3Type:0,Au1full:3,Au2Type:7,Au1pos:"",Au3pos:"0 9 10 -20"})){
    let old=bank[k];bank[k]=v;expect(!test(1),k);bank[k]=old;
}
bank.Au1pos+=" R";expect(!test(1),"lost parent");
bank.Au1rel="B";expect(test(1),"relative zero");
kind=4;expect(!test(2),"reused type");kind=6;
bag["UMS.xml.44"]="UI/Other";expect(!test(0)&&!test(2),"reused handle");
bank={};expect(test(0,0)&&test(1,0)&&test(2,0)&&!test(2,44),"absent panel");
""")
print("PASS startup panel AST, packed guards, seat roster and placement readback")

record=source.replace("int gv_ui;", "struct Panel { int bar; }; Panel gv_ui;").replace(
    "gv_ui=Dialog", "gv_ui.bar=Dialog").replace("SetPosition(gv_ui,","SetPosition(gv_ui.bar,").replace(
    "    return true;", """    DialogControlSetSize(gv_ui.bar,PlayerGroupAll(),120,30);
    DialogControlHookupStandard(c_triggerControlTypeButton,("UI/Other" + IntToString(1)));
    return true;""")
code,report=generate(record,[],[],expanded=True)
assert "StartupSize49\tControl\tgv_ui.bar" in report,report[:700]
assert check(code)==1
anchor = "void MoveOther(int other){DialogControlSetPositionRelative(other,PlayerGroupAll(),c_anchorTop,gv_ui,c_anchorTop,0,0);}"
anchored, details = generate(source + anchor, [], [], expanded=True)
assert "StartupPosition48\tControl\tgv_ui" in details
stream = list(tokens(anchored))
assert verify_stock_panels(stream, pairs(stream), details.splitlines()) == 1
for action in ("void Alias(){Other(gv_ui);}", "void Toggle(){DialogControlSetVisible(gv_ui.bar,PlayerGroupAll(),true);}"):
    assert "StartupSize49" not in generate(record+action,[],[],expanded=True)[1]
assert "StartupSize49" not in generate(record.replace("UI/Other","UI/B"),[],[],expanded=True)[1]
assert "StartupSize49" not in generate(record.replace("IntToString(1)", "IntToString(DialogControlLastCreated())"),[],[],expanded=True)[1]
try:
    check(code.replace("UMSF49_SizedPanel(","UMSF48_PanelState("))
except ValueError:
    pass
else:
    raise AssertionError("Missing size checks")
vm.eval("""
bag["UMS.xml.44"]="UI/Body";
const DataTableGetInt=(_,k)=>bag[k]||0;
const DialogControlGetWidth=(id,p)=>{if(id===72)throw Error("inherited width");return p*10;};
const DialogControlGetHeight=(id,p)=>{if(id===72)throw Error("inherited height");return p+1;};
function DataTableSetInt(_,k,v){bag[k]=v}
function sizeTest(phase){return UMSF49_SizedPanel("A",44,"UI/Body",phase)}
bank={ALive:true,ASeats48:27,Au1Type:7,Au3Type:7,Au4Type:7,
      Au1full:1,Au3full:1,Au4full:2,Au1pos:"0 0 0 -20",Au3pos:"0 0 10 -20"};
expect(sizeTest(0)&&bag["UMS.ui.44.3W"]===30,"sample");
expect(!sizeTest(1),"no dimensions");
for(const p of [1,3,4]){
    let k="Au"+p;
    bank[k+"HasW"]=true;
    bank[k+"W"]=10*UMS_GetMappedPlayer(p);
    bank[k+"H"]=1+UMS_GetMappedPlayer(p);
}
expect(sizeTest(1)&&sizeTest(2),"mapped size");
bank.Au3W=30;
expect(!sizeTest(2),"wrong seat");
""")
print("PASS record field size, computed sibling paths, alias rejection and mapped readback")

vm.eval("""
const savedPanel=bank;
kind=12;bag["UMS.xml.72"]="UI/Slot";bag["UMS.ctor.72"]=3;
function slotSize(phase){return UMSF50_SizedControl("S",72,"UI/Slot",phase,12)}
for(let i=0;i<100;i++){
    bank={SLive:true,SSeats48:27,Su1Type:13,Su3Type:13,Su4Type:13,
        Su1full:1,Su3full:1,Su4full:2,Su1pos:"0 0 0 -20",Su3pos:"0 0 10 -20"};
    expect(slotSize(0)&&slotSize(1)&&slotSize(2),"inherited dimensions");
    expect(bank.Su3Size53===1&&!bank.Su2Size53,"seat membership");
    delete bank.Su3Size53;
    expect(!slotSize(1),"lost inheritance");
    bank.Su3Size53=1;bank.Su3HasW=true;
    expect(!slotSize(1),"conflicting explicit size");
    delete bank.Su3HasW;
    bag["UMS.ui.72.4W"]=0;
    expect(!slotSize(2)&&!slotSize(0),"new or incomplete dimensions");
    delete bag["UMS.ui.72.4W"];
}
bank=savedPanel;kind=6;
""")
print("PASS inherited stock button dimensions, partial writes and mapped overrides x100")

# Native factories use the same roster but have no XML path and cannot
# legitimately be missing, even before restore starts.
install(vm,galaxy("NativePanel50"))
vm.eval("""
function UMS_SaveBool(k,v){bank[k]=v;}
function native(phase,id=44){return UMSF50_NativePanel("A",id,"",phase)}
expect(!native(0),"XML alias");
delete bag["UMS.xml.44"];
bank.Au3W=40;
delete bank.ALive;
for(let i=0;i<100;i++){
    expect(native(0)&&bank.ALive&&bag["UMS.ui.44.4W"]===40,"native dimensions");
    expect(native(1)&&native(2),"mapped native panel");
    bank.Au3W=0;
    expect(!native(2),"wrong mapped width");
    bank.Au3W=40;
    bank.ALive=false;
    expect(!native(1),"missing presence");
}
expect(!native(0,0),"missing panel");
kind=42;
expect(!native(0),"wrong native type");
kind=6;
bag["UMS.xml.44"]="UI/Body";
""")
print("PASS native panel presence, seat remapping and size verification")

# Stock buttons share the same position codec, but their type must
# agree with the hookup and every saved seat, even after remapping.
button=source.replace("c_triggerControlTypePanel","c_triggerControlTypeButton")
button_code,report=generate(button,[],[],expanded=True)
assert "Startup button, position only" in report
assert check(button_code)==1
try:
    check(button_code.replace("UMSF49_ButtonState(","UMSF48_PanelState("))
except ValueError:
    pass
else:
    raise AssertionError("button accepted panel guard")
vm.eval("""
kind=12;bag["UMS.xml.44"]="UI/Body";
bank={ALive:true,ASeats48:27,Au1Type:13,Au3Type:13,Au4Type:13,
      Au1full:1,Au3full:1,Au4full:2,Au1pos:"0 0 0 -20",Au3pos:"0 0 10 -20"};
for(let i=0;i<100;i++){
    for(let phase=0;phase<3;phase++)
        expect(UMSF49_ButtonState("A",44,"UI/Body",phase),"button phase");
    x=10;bag["UMS.VerifyError"]="";
    UMSX_CheckStock47("A",44);
    expect(!bag["UMS.VerifyError"],"mapped button");
    x=13;UMSX_CheckStock47("A",44);
    expect(bag["UMS.VerifyError"].includes("P4"),"wrong button offset");
}
bank.Au3Type=7;
expect(!UMSF49_ButtonState("A",44,"UI/Body",1),"panel in button record");
""")

vm.eval("""
function DataTableSetBool(_,key,v){bag[key]=v;}
function UMSX_LayoutParent(key,parent){bag[key+"P"]=parent;}
x=0;
UMSX_StockPosition47(44);
expect(bag["44-4"]==="0 0 0 -20" && bag["44-3F"]===true,"baseline geometry");
x=37;
UMSX_StockPosition47(44);
expect(bag["44-4"]==="0 0 37 -20" && !("44-2" in bag),"updated seat geometry");
UMSX_StockPosition47(45);
expect(!("45-4" in bag),"unbound XML button");
""")
print("PASS stock button geometry capture, owner path, remapped seats and type mismatch")

# The combined tree sees the private panel even when the editor moves
# the whole script into an include. A second writer invalidates the proof.
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
for extra in ("", "void Touch(){gv_ui=0;}"):
    state = scan_scripts(ET.Element("TriggerData"), extra, {Path("UI.galaxy"): source})
    assert "gv_ui" in state.include_names
    assert ("gv_ui" in state.private_include_names) == (not extra)
    _, review = generate(extra+"\n"+source, [], [], expanded=True, scripts=state)
    assert ("StartupPosition48\tControl\tgv_ui" in review) == (not extra)

# The first child takes over LastCreated. Its own writes cannot certify
# parent placement and its colour/texture do not escape the parent's ID.
cursor = source.replace("DialogControlSetPosition(gv_ui,PlayerGroupAll(),c_anchorTop,0,50);", """
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),1100,200);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorBottom,0,0);
    DialogControlCreateInPanel(DialogControlLastCreated(),c_triggerControlTypeImage);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),500,100);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorBottom,0,0);
    DialogControlCreateInPanel(gv_ui,c_triggerControlTypeLabel);""")
layer_code, layer_report = generate(cursor, [], [], expanded=True)
assert "StartupSize49\tControl\tgv_ui" in layer_report, layer_report[:690]
assert "position and size (1 writes)" in layer_report
stream=list(tokens(layer_code))
assert verify_stock_panels(stream, pairs(stream), layer_report.splitlines()) == 1
for old, new in (("1100,200", "Hidden(),200"),
                 ("1100,200);", "1100,200); Wait(0.1,1);"),
                 ("DialogControlCreateInPanel(DialogControlLastCreated()", "Unknown(DialogControlLastCreated()"),
                 ("DialogControlSetSize(", "Alias(DialogControlLastCreated());DialogControlSetSize("),
                 ("gv_ui,c_triggerControlTypeLabel", "gv_ui,UserType()"),
                 ("DialogControlSetPosition(", "if (foo) DialogControlSetPosition(")):
    assert "StartupSize49" not in generate(cursor.replace(old, new, 1), [], [], expanded=True)[1], old
