"""An XML field is complete only with a checked assignment for every slot."""
import sys
from pathlib import Path
import quickjs
from widget_vm48 import install
from ums_scenario.compiler.stock_slots import StockSlots
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import pairs,tokens
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_dialog_routes import verify_stock_panels

source="""int[4] gv_frames;
trigger gt_setup;
void InitGlobals() {
 int i;
 for(i=0;i<4;i+=1){gv_frames[i]=c_invalidDialogControlId;}
}
bool Setup(bool test,bool run){
 if(!run){return true;}
 DialogControlHookupStandard(c_triggerControlTypePanel,"UI/Cell2");
 gv_frames[1]=DialogControlLastCreated();
 DialogControlHookupStandard(c_triggerControlTypePanel,"UI/Cell1");
 gv_frames[2]=DialogControlLastCreated();
 DialogControlHookupStandard(c_triggerControlTypeLabel,"UI/Other");
 return true;
}
void Register(){gt_setup=TriggerCreate("Setup");TriggerAddEventMapInit(gt_setup);}
void InitMap(){InitGlobals();Register();}
void Move(int cell){DialogControlSetPosition(gv_frames[cell],PlayerGroupAll(),c_anchorTop,0,20);}
"""

def import_roster(entry, provider):
    from xml.etree import ElementTree
    from ums_scenario.analysis.globals import scan_scripts
    state = scan_scripts(ElementTree.Element("TriggerData"), entry, {"Roster.galaxy": provider})
    assert "StartRoster" not in state.private_include_names
    return generate(entry+"\n"+provider, [], [], expanded=True, scripts=state)


def check(code, rows):
    stream = list(tokens(code))
    return verify_stock_panels(stream, pairs(stream), rows.splitlines())


a, r = generate(source, [], [], expanded=True)
assert "LayoutSlots50" in r and check(a, r) == 1

assert "2 bindings, 2 vacant slots." in r
from ums_scenario.presentation import index_table_names
assert check(index_table_names(a), r) == 1
for src in [
    source.replace("UI/Other", "UI/Cell1"),
    source.replace("UI/Cell2", "UI/Cell1"),
    source.replace("gv_frames[2]", "gv_frames[1]"),
    source.replace("Register();", "Register(); Register();"),
    source.replace("InitGlobals();", "InitGlobals(); InitGlobals();"),
    source.replace("InitGlobals();", 'TriggerCreate("InitGlobals"); InitGlobals();'),
    source.replace("DialogControlHookupStandard(c_triggerControlTypeLabel", "Other(DialogControlLastCreated());DialogControlHookupStandard(c_triggerControlTypeLabel"),
    source + "void Foreign(){Other(gv_frames[1]);}",
    source + "void Foreign(){DialogControlDestroy(gv_frames[2]);}",
    source + "void Foreign(){DialogControlSetVisible(gv_frames[1],PlayerGroupAll(),true);}",
    source + "void Foreign(){TriggerAddEventDialogControl(gt_setup,1,gv_frames[1],0);}",
]:
    assert "LayoutSlots50" not in generate(src, [], [], expanded=True)[1], src

def reject(code, rows):
    try:
        check(code, rows)
    except ValueError:
        return
    raise AssertionError("an invalid layout array was accepted")


indexed = index_table_names(a)
assert "UMSX_TableKey(channel)" in indexed
reject(indexed.replace("UMSX_TableKey(channel)", "UMSX_TableKey(other)"), r)
for x,y in [
    ("i0,0)) { return; }", "i0,1)) { return; }"),
    ("i0,2)) { return false; }", "i0,1)) { return false; }"),
    ("IntToString(i0),0,i0,1", "IntToString(i0),0,i0,2"),
    ('key+"Panel48",-1', 'key+"Panel48",0'),
    ('slot==1', 'slot==2'),
    ('UMSX_DialogControlHookupStandard(c_triggerControlTypePanel,"UI/Cell2")',
     'UMSX_DialogControlHookupStandard(c_triggerControlTypePanel,"UI/Cell1")'),
    ('gv_frames[i0]=c_invalidDialogControlId;', 'gv_frames[i0]=0;'),
]:
    assert x in a, x
    reject(a.replace(x,y),r)
for x,y in [
    ("LayoutSlots50", "Missing"),
    ("Startup layout array.", "Other."),
    ("i0==1 ", "i0==2 "),
    ("TriggerAddEventMapInit.", "Other."),
    ('4\tc_triggerControlTypePanel\t0', '4\tc_triggerControlTypePanel\t1'),
]:
    assert x in r, x
    reject(a,r.replace(x,y))

# SDK loops may route two positions to opposite ends of a sparse table.
def loop(start,end,exchange,to):
    return f"""
    IntLoopBegin({start},{end});
    for(; !IntLoopDone(); IntLoopStep()) {{
        if ((IntLoopCurrentDeprecated()=={exchange})) {{
            DialogControlHookupStandard(c_triggerControlTypeButton,("UI/Cell{exchange}"+""));
            gv_frames[{to}] = DialogControlLastCreated();
        }}
        else {{
            DialogControlHookupStandard(c_triggerControlTypeButton,("UI/Cell"+IntToString(IntLoopCurrentDeprecated())));
            gv_frames[IntLoopCurrentDeprecated()] = DialogControlLastCreated();
        }}
    }}
    IntLoopEnd();
    """


loops = source[:source.index(" DialogControlHookup")] + loop(1,2,2,4) + loop(3,4,4,2) + source[source.index(" DialogControlHookupStandard(c_triggerControlTypeLabel"):]
loops = loops.replace("int[4]", "int[5]").replace("i<4","i<5") + """
void Size(int j){ DialogControlSetSize(gv_frames[j],PlayerGroupAll(),50,50); }
void Offset(int a){DialogControlSetPositionRelative(a,PlayerGroupAll(),c_anchorTop,gv_frames[1],c_anchorBottom,1,1);}
"""
code, rows = generate(loops, [], [], expanded=True)
assert "LayoutSlots50" in rows and check(code, rows)==1, rows[:1300]
assert 'i0==2 "UI/Cell4"' in rows and 'i0==4 "UI/Cell2"' in rows
assert 'UMSF50_SizedControl(key,id,"UI/Cell4"' in code
reject(code.replace('UMSF50_SizedControl(key,id,"UI/Cell4"', 'UMSF49_StockState(key,id,"UI/Cell4"'), rows)
for src in [
    loops.replace('IntLoopEnd();','IntLoopEnd();Foreign(DialogControlLastCreated());',1),
    loops.replace('gv_frames[4]', 'gv_frames[1]'),
    loops.replace('IntLoopBegin(3,4);','IntLoopBegin(3,2);'),
    loops.replace('c_triggerControlTypeButton','c_triggerControlTypeImage',1)
]:
    assert "LayoutSlots50" not in generate(src,[],[],expanded=True)[1]

# Exercise generated dispatch with a fresh engine handle on every load.
vm = quickjs.Context()
plan = StockSlots(4, "c_triggerControlTypePanel", False, ((1,'"UI/Cell2"'), (2,'"UI/Cell1"')))
install(vm,plan.render("gv_frames[i0]"))
vm.eval("""
const state={},ids={}, c_triggerControlTypePanel=6;
let reason;
function DataTableSetString(_,k,v){reason=k}
function UMS_SaveInt(k,v){state[k]=v}
function UMS_LoadInt(k){return state[k]??0}
function UMS_LoadBool(k){return state[k]??false}
function UMSF49_StockState(k,id,path,phase,kind){
    if (kind!==6 || (phase!==1 && path!==ids[id])) return false;
    if (phase===0) state[k]=path;
    return state[k]===path;
}
const slot=""" + plan.symbol("gv_frames[i0]") + """;
for(let n=0;n<100;n++){
    let id=100+2*n;
    ids[id]="UI/Cell2"; ids[id+1]="UI/Cell1";
    for(let i=0;i<4;i++){
        const key="K"+i, live=i===1||i===2, handle=live?id+i-1:-1;
        if(!slot(key,handle,i,0)) throw new Error("capture");
        state[key+"Live"]=live;
        if(!slot(key,0,i,1) || !slot(key,handle,i,2)) throw new Error("restore");
        if(slot(key,live?id+2-i:id,i,2)) throw new Error("wrong slot");
        if(!live){
            delete state[key+"Panel48"];
            if(slot(key,0,i,1) || reason!=="UMS.Block") throw new Error("corruption");
        }
    }
}
""")
print("PASS direct/looped XML slots, exchanged indices, empty slots, new handles and corrupted rosters")


# The installer retains the editable map in an include. Only the entry
# call may be shared. Array, handle and helper access are still private.
entry = 'include "Roster"\nvoid InitMap(){libNtve_InitLib();StartRoster();}'
provider = source.replace("InitMap", "StartRoster")
adapter, review = import_roster(entry, provider)
assert "LayoutSlots50" in review and check(adapter, review) == 1
for bad_entry in (
    entry.replace("StartRoster();", "StartRoster();StartRoster();"),
    entry.replace("StartRoster();", "if(false){StartRoster();}"),
    entry + "void Reenter(){StartRoster();}",
    entry + 'void Later(){TriggerCreate("StartRoster");}',
    entry + "void Other(){DialogControlSetPosition(gv_frames[1],PlayerGroupAll(),c_anchorTop,0,20);}",
):
    assert "LayoutSlots50" not in import_roster(bad_entry, provider)[1]
print("PASS single imported startup chain, reentry and cross-file conflicts")
