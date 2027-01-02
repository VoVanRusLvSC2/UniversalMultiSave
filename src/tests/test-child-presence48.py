"""Child presence must agree with the parent before capture and rollback."""
from pathlib import Path
import sys
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key
from ums_scenario.templates import Lifecycle, galaxy
from ums_scenario.verification.child_presence import verify_child_presence
from widget_vm48 import install
import quickjs

source="""
struct Menu { int lv_window; int lv_button; };
Menu gv_menu;
void Open() {
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    gv_menu.lv_window=DialogLastCreated();
    DialogControlCreate(gv_menu.lv_window,c_triggerControlTypeButton);
    gv_menu.lv_button=DialogControlLastCreated();
}
"""
code,report=generate(source,[],[],expanded=True,lifecycle=Lifecycle())
rows=report.splitlines()
child=binding_key("gv_menu.lv_button","Control")
owner=binding_key("gv_menu.lv_window","Dialog")

def check(program, inventory=rows):
    stream=list(tokens(program))
    verify_child_presence(stream,pairs(stream),inventory)

check(code)
startup=rows+["StartupPresence50\tDialog\tgv_menu.lv_window\ttrue",
              "StartupPresence50\tDialog\tother[i0]\t(i0<3)"]
marker=f'k="{owner}";'
guard='if (!UMSF50_StartupPresence(k,gv_menu.lv_window,true)) { return; }'
start=code.index(marker,code.index("void UMS_AutoSave("))+len(marker)
guarded=code[:start]+guard+code[start:]
check(guarded,startup)
permanent=startup+["StaticChild50\tControl\tgv_menu.lv_button\tgv_menu.lv_window\tc_triggerControlTypeButton\t480\t240"]
def permanent_child():
    program=galaxy("StaticChild50")+"\n"+guarded
    for phase, signature in enumerate(("void UMS_AutoSave(", "bool UMS_AutoCheckFields(", "bool UMSX_Prepare(")):
        statement=f'k="{child}";'
        if phase==0:
            i=program.index(statement,program.index(signature))+len(statement)
            prefix=""
        else:
            i=program.index("\n}",program.index(signature))
            prefix=statement
        fail="return;" if phase==0 else "return false;"
        insert=prefix+f'if(!UMSF50_StaticChild(k,gv_menu.lv_button,c_triggerControlTypeButton,480,240,{phase})){{{fail}}}'
        if phase==0:
            insert+='DataTableSetBool(true,"UMS.absoluteMenu."+IntToString(gv_menu.lv_button),true);'
        program=program[:i]+insert+program[i:]
    return program

static=permanent_child()
check(static,permanent)
for old,new in (("480,240,1","480,240,2"),("480,240,2","480,250,2"),
                ("UMS.absoluteMenu.","other."),("kind+2","kind+1")):
    assert old in static
    try:
        check(static.replace(old,new),permanent)
    except ValueError:
        continue
    raise AssertionError(old)
absolute=rows+["AbsoluteLayout47\tControl\tgv_menu.lv_button"]
layout=code.replace("UMSX_CheckStock47(k,gv_menu.lv_button)", "UMSX_CheckStockLayout47(k,gv_menu.lv_button,true)")
assert layout!=code
check(layout,absolute)
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_dialog_routes import verify_stock_panels

def stock(program, inventory):
    stream=list(tokens(program))
    return verify_stock_panels(stream,pairs(stream),inventory)

relative_call="UMSX_StockPosition47(gv_menu.lv_button);"
fixed_call="UMSX_StockLayout47(gv_menu.lv_button,true);"
fixed=layout.replace(relative_call,fixed_call)
assert stock(code,rows)==stock(fixed,absolute)==1
for program,inventory in [
    (layout,absolute),
    (fixed,rows),
    (fixed.replace(fixed_call,fixed_call.replace("true","false")),absolute),
    (fixed.replace(fixed_call,fixed_call+relative_call),absolute),
    (code.replace(relative_call,relative_call+fixed_call),rows),
    (fixed.replace("k,gv_menu.lv_button,true);","k,gv_menu.lv_button,false);"),absolute),
]:
    try:
        stock(program,inventory)
    except ValueError:
        continue
    raise AssertionError("incorrect stock layout mode")

for program,inventory in [
    (guarded,rows),
    (code,startup),
    (guarded.replace(guard,guard.replace("true","false")),startup),
    (guarded.replace(guard,guard.replace("gv_menu.lv_window","other")),startup),
    (layout,rows),
    (code,absolute),
    (layout.replace("k,gv_menu.lv_button,true","k,gv_menu.lv_button,false"),absolute),
    (code.replace('CheckChildRecord("'+child+'"','CheckChildRecord("'+owner+'"'),rows),
    (code.replace("DialogControlGetDialog(gv_menu.lv_button)!=","DialogControlGetDialog(gv_menu.lv_button)=="),rows),
    (code.replace("UMSF48_CheckChildBinding(k,gv_menu.lv_button,gv_menu.lv_window)",
                  "UMSF48_CheckChildBinding(k,gv_menu.lv_button,gv_other)"),rows),
    (code.replace('+"Child",2','+"Child",1'),rows),
    (code.replace('+"Live",gv_menu.lv_window','+"Live",gv_other'),rows),
    (code.replace("state==2 &&", "state==1 &&"),rows),
    (code,[r for r in rows if not r.startswith("ChildPresence48")]),
]:
    try:
        check(program,inventory)
    except ValueError:
        continue
    raise AssertionError("incorrect presence route")
print("PASS child capture and preflight reject missing, reversed or unrelated owner routes")

from widget_vm48 import install_slot_checks
vm=quickjs.Context()
install_slot_checks(vm)
from widget_vm48 import install_dialog_registry
install_dialog_registry(vm,builder=True)
vm.eval("const c_triggerControlTypeButton=2,c_triggerControlTypeEditBox=7,IntToString=String;")
vm.eval("""
let bank=new Map(),errors=[],payloads=0,reads=0,actual=2;
let gv_menu={lv_window:2,lv_button:9};
const UMS_LoadInt=k=>bank.get(k)||0, UMS_LoadBool=k=>!!bank.get(k);
const UMS_LoadString=k=>bank.get(k)||"";
const UMS_SaveInt=(k,v)=>bank.set(k,v),UMS_SaveBool=UMS_SaveInt,UMS_SaveString=UMS_SaveInt;
function DialogControlGetDialog(id){reads++;return actual;}
function DataTableSetString(_,k,v){errors.push([k,v]);}
let samples=0;
function UMSX_StockPosition47(id){if(id!==9)throw Error(id);samples++;}
function UMSX_Control(k){bank.set(k+"Seats48",1);if(samples!==payloads+1)throw Error("sample order");payloads++;}
""")
for signature in ("bool UMSF48_CheckChildBinding","bool UMSF48_CheckChildRecord","void UMS_AutoSave","bool UMS_AutoCheckFields"):
    start=code.index(signature+"(")
    install(vm,code[start:code.index("\n}",start)+2])
vm.set("child",child+"Child")
vm.set("owner",owner+"Live")
vm.eval("""
function expect(ok){if(!ok)throw Error(JSON.stringify(errors))}
UMS_AutoSave();captureWindows();
expect(payloads===1 && reads===1 && bank.get(child)===2 && bank.get(owner));
for(let state of [-1,0,1,2,3]){
    for(let present of [false,true]){
        errors=[];
        bank.set(child,state);
        bank.set(owner,present);
        let valid=state===0 || state===1 || (state===2 && present);
        expect(UMS_AutoCheckFields(false,true)===valid);
        expect(valid ? !errors.length : errors[0][0]==="UMS.Block");
    }
}
bank.delete(child);
expect(UMS_AutoCheckFields(false,true) && reads===1);
errors=[];
actual=3;
UMS_AutoSave();
expect(errors.length===1 && reads===2 && payloads===1 && !bank.has(child));
gv_menu.lv_window=0;
UMS_AutoSave();
expect(errors.length===2 && reads===2 && payloads===1);
gv_menu.lv_button=0;
UMS_AutoSave();
expect(errors.length===2 && reads===2 && bank.get(child)===1 && UMS_AutoCheckFields(false,true));
expect(samples===1);
let key=child.slice(0,-5);
expect(UMSF48_CheckChildBinding(key,0,0));
expect(!UMSF48_CheckChildBinding(key,9,2));
bank.set(child,2);
expect(!UMSF48_CheckChildBinding(key,9,2));
expect(UMSF48_CheckChildBinding(key,9,3));
""")
print("PASS orphaned payload rejected before mutation, legacy absence retained, foreign capture stops before payload")

from ums_scenario.verification.click_routes import verify_click_routes
from ums_scenario.verification.live_owners import verify_live_owners

box=source.replace("DialogControlCreate(gv_menu.lv_window,c_triggerControlTypeButton);",
    'libNtve_gf_CreateDialogItemCheckBox(gv_menu.lv_window,20,20,c_anchorTop,0,0,StringToText(""),false);')+"""
trigger gt_select;
bool OnSelect(bool a,bool b){
    if(EventDialogControl()==gv_menu.lv_button){return true;}
    return false;
}
void InitMap(){
    gt_select=TriggerCreate("OnSelect");
    TriggerAddEventDialogControl(gt_select,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeChecked);
}
"""
script,log=generate(box,[],[],expanded=True,lifecycle=Lifecycle())
assert "ChildChecked49" in log and "BuilderCheckbox49" in log, log
for expected,text in ((True,box),(False,box.replace("EventTypeChecked","EventTypeClick"))):
    stream=list(tokens(script+text))
    verify_live_owners(stream,pairs(stream),log.splitlines())
    try:
        verify_click_routes(stream,pairs(stream),log.splitlines())
    except ValueError:
        if expected: raise
    else:
        assert expected
print("PASS child checkbox requires an unchanged wildcard checked event")
