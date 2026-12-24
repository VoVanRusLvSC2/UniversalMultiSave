from pathlib import Path
import sys
from audit_actions import audit_getters
from ums_scenario.frontend.recovery_ast import private_boards
from ums_scenario.fields import generate
from ums_scenario.analysis.actions import route_observers
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_startup_bindings,tokens,pairs

sample="""int gv_table = c_boardNone;
void Score(){
 if (gv_table!=c_boardNone) {BoardDestroy(gv_table);}
 BoardCreate(2,12,StringToText("Points"),Color(100,100,100));
 gv_table=BoardLastCreated();
 BoardSetState(BoardLastCreated(),PlayerGroupSingle(1),c_boardStateShowing,true);
 BoardMinimizeSetState(BoardLastCreated(),PlayerGroupAll(),true);
 BoardItemSetSortValue(BoardLastCreated(),1,1,0);
 BoardSort(BoardLastCreated(),2,false,0);
}
"""
assert private_boards(sample)=={"gv_table"}
for name in ("BoardSetState","BoardSort","BoardMinimizeSetState","BoardItemSetSortValue"):
    assert route_observers(sample).count("UMSX_"+name+"(")==1
for invalid in ["Read(gv_table);","BoardSetName(gv_table,null,null);","Other(BoardLastCreated());",
                "gv_table=12;","int gv_table;"]:
    assert not private_boards(sample+"void OtherUse(){"+invalid+"}")
assert not private_boards(sample.replace("BoardSort(","Wait(1,c_timeGame);BoardSort("))
assert not private_boards(sample.replace('"Points"',"gv_currentTitle"))
assert not private_boards(sample.replace("Color(100","Color(gv_color"))
assert not private_boards(sample.replace("2,false,0","2,false,gv_priority"))
code,report=generate(sample,(),(),expanded=True)
assert "Supported\tint\tgv_table\tPrivate board slot." in report
for bad in ("","UMSX_BoardIO(true)","UMSX_BoardIO(false)","UMSX_PrivateBoard47(k,gv_table,false)"):
    stream=list(tokens(code.replace(bad,"Missed()") if bad else code))
    try: verify_startup_bindings(stream,pairs(stream),report.splitlines())
    except ValueError: assert bad
    else: assert not bad
print("PASS private board AST rejects escaping IDs, waits and unseen writers, validates packed transfer")
guard="""kind=DialogControlGetType(id);
if ((kind==c_triggerControlTypeSlider || kind==c_triggerControlTypeProgressBar) && UMSX_StandardControl(id)) {
    DialogControlGetPropertyAsFixed(id,c_triggerControlPropertyMinValue,p);
}"""
audit_getters(guard)
for bad in [guard.replace("Slider","Image"),guard.replace("Fixed(id,","Fixed(other,"),
            guard.replace("UMSX_StandardControl","Other"),guard+"DialogControlGetPropertyAsFixed(id,c_triggerControlPropertyMaxValue,p);"]:
    try: audit_getters(bad)
    except ValueError: continue
    raise AssertionError(bad)
print("PASS minimum and maximum reads require guarded standard-control scope")

import quickjs,re
from ums_scenario.templates import galaxy
vm=quickjs.Context()
vm.eval("""
let bag={BoardSlots:2,k:3,kBoard:1,BD1_live:5,BD1_birth:10,BD1_sorts:2};
let state={birth:10,count:4,sorts:2}, issue="";
const UMSX_BoardSlot=id=>id===99?1:0, UMS_LoadInt=k=>bag[k]||0, IntToString=String;
const UMSX_BoardKey=id=>"",DataTableGetInt=(_,k)=>state[k]||0;
function DataTableSetString(_,k,msg){issue=k+" "+msg;}
function run(id,save=false){issue="";check("k",id,save);return issue;}
"""+re.sub(r"(?m)^    (int|string) ","    let ",galaxy("PrivateBoard").replace(
    "void UMSX_PrivateBoard47(string key,int id,bool save)","function check(key,id,save)")))
assert vm.eval("!run(99)&&run(98,true).includes('UMS.Block')")
assert vm.eval("run(0).includes('reference')")
assert vm.eval("state.birth=11;run(99).includes('identity')")
assert vm.eval("state.birth=10;state.count=2;run(99).includes('identity')")
assert vm.eval("state.count=4;state.sorts=1;run(99).includes('identity')")
assert vm.eval("bag.k=0;bag.kBoard=0;!run(0)&&!!run(99)")
print("PASS fresh scoreboard handle rebind, missing and stale slots, changed birth, cells and sort count")
