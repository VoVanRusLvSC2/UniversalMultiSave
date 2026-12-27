from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners

source = """
trigger gt_Init;

int[17] gv_window;
int[17] gv_progress;
int[17] gv_title;
bool Boot(bool testIt,bool runIt){
    playergroup group;
    int i;
    if (!runIt) {return true;}
    group=PlayerGroupActive();
    i=-1;
    while(true) {
        i=PlayerGroupNextPlayer(group,i);
        if (i<0) {break;}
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
    return true;
}
void InitTrigger(){
 gt_Init=TriggerCreate("Boot");
 TriggerAddEventMapInit(gt_Init);
}
void InitMap(){InitTrigger();}
"""
code,report=generate(source,(),(),expanded=True)

def verify(text):
    stream = list(tokens(text))
    verify_live_owners(stream,pairs(stream),report.splitlines())


assert "AtomicWindow50\tDialog\tgv_window[i0]\tgv_progress[i0],gv_title[i0]" in report
verify(code)
for old,new in (("gv_title[i]=", "gv_title[0]="),
                ("gv_title[i]=", "Wait(1.0, c_timeGame); gv_title[i]="),
                ("int[17] gv_title", "int[16] gv_title"),
                ("gv_progress[i]=", "i+=1; gv_progress[i]="),
                ("gv_progress[i]=", "Unknown(); gv_progress[i]="),
                ("gv_title[i]=", "DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton); gv_title[i]="),
                ("    return true;", "    Borrow(DialogControlLastCreated()); return true;")):
    assert old in source
    assert "AtomicWindow50" not in generate(source.replace(old,new),(),(),expanded=True)[1],old

for old,new in (("UMSF50_FamilySlot(\"", "Missing(\""),
                ("Broken dialog family ", "Skipped "),
                ("(int i0) {\n    if (gv_progress[i0]", "(int i0) {\n    if (gv_progress[0]"),
                ("gv_title[i0]=c_invalidDialogControlId;", "gv_title[0]=c_invalidDialogControlId;")):
    assert old in code,old
    try:
        verify(code.replace(old,new))
    except ValueError:
        continue
    raise AssertionError(old)

import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_dialog_routes import dialog_callbacks, verify_dialogs


def audit_routes(text):
    stream = list(tokens(text))
    rows = report.splitlines()
    verify_dialogs(stream,pairs(stream),dialog_callbacks(rows),rows)


audit_routes(code)
import quickjs
from widget_vm48 import install
from ums_scenario.presentation import binding_key
from ums_scenario.templates import galaxy

key = binding_key("gv_window[i0]","Dialog")
for args in ("0", "", "i1"):
    changed = code.replace("UMSX_Retire"+key+"(i0);", "UMSX_Retire"+key+"("+args+");")
    assert changed!=code
    try:
        audit_routes(changed)
    except ValueError:
        continue
    raise AssertionError("Wrong seat accepted")
start = code.index("void UMSX_Retire"+key+"(")
vm = quickjs.Context()
install(vm,code[start:code.index("\n}",start)+2])
install(vm,galaxy("AtomicWindow50"))
vm.eval("""
let gv_window=[1,2],gv_progress=[3,4],gv_title=[5,6],log=[],errs=[];
let c_invalidDialogId=0,c_invalidDialogControlId=0,record=2,live=true;
function UMS_LoadInt(){return record}
function UMS_LoadBool(){return live}
function DataTableSetString(_,k,v){errs.push(v)}
function IntToString(i){return String(i)}
function DialogControlGetDialog(c){return c%2?1:2}
function UMS_RegisterControl(k,v){log.push(k)}
function UMS_RegisterDialog(k,v){log.push(k)}
function UMSL47_ForgetControl(c){log.push(c)}
function UMSX_DialogDestroy(d){log.push(d)}
""")
vm.eval("const retire=UMSX_Retire"+key)
assert vm.eval("""
gv_title[1]=5; retire(1);
errs.length===1 && log.length===0 && gv_window[1]===2 && gv_progress[1]===4
""")
assert vm.eval("""
for(let i=0;i<100;i++){
    gv_window[1]=2; gv_progress[1]=4; gv_title[1]=6;
    log=[]; retire(1);
    if(log.length!==6 || log.some(k=>typeof k==='string' && !k.endsWith('_1')) ||
       gv_window[0]!==1 || gv_progress[0]!==3 || gv_title[0]!==5 ||
       gv_window[1] || gv_progress[1] || gv_title[1]) throw Error('cross-slot retirement');
}
errs.length===1
""")
for live,record in ((True,0),(False,0),(True,1),(False,2),(True,2),(False,1)):
    vm.eval(f"live={str(live).lower()}; record={record}")
    assert vm.eval('UMSF50_FamilySlot("p","c")') == (record>0 and (record>1)==live)
print("PASS indexed windows, ownership, 100 isolated retirements and damaged slots")
