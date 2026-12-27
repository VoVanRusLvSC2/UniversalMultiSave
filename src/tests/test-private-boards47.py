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

def panel(name, cols):
    return f"""
int gv_{name};
void make{name}(){{
    BoardCreate({cols},2,StringExternal("{name}"),Color(100,100,100));
    gv_{name}=BoardLastCreated();
    BoardItemSetText(BoardLastCreated(),1,1,StringExternal("Info"));
    BoardShowAll(true,PlayerGroupAll());
    Wait(1,c_timeGame);
    BoardItemSetText(gv_{name},1,1,StringExternal("Later"));
}}
"""

multi = panel("waves",2)+panel("kills",3)+"""
void InitGlobals(){gv_waves=c_boardNone;gv_kills=c_boardNone;}
void InitMap(){InitGlobals();}
"""
assert private_boards(multi)=={"gv_waves","gv_kills"}
for bad in (multi.replace("BoardCreate(3","BoardCreate(2"),
            multi.replace("BoardShowAll","Other",1),
            multi.replace("gv_kills=BoardLastCreated","gv_waves=BoardLastCreated"),
            multi.replace("BoardItemSetText(gv_kills","BoardItemSetText(BoardLastCreated()"),
            multi.replace("gv_kills=BoardLastCreated","Wait(1,0);gv_kills=BoardLastCreated"),
            multi.replace("InitGlobals();","InitGlobals();InitGlobals();"),
            multi+"void Leak(){Export(gv_kills);}",
            multi+"void BoardShowAll(bool b,playergroup g){}"):
    assert not private_boards(bad), bad
code,report=generate(multi,(),(),expanded=True)
assert report.count("Private board slot.")==2
stream=list(tokens(code))
verify_startup_bindings(stream,pairs(stream),report.splitlines())
assert route_observers(multi).count("UMSX_BoardShowAll(")==2
print("PASS independent scoreboard builders, cursor fences and distinct constructor identities")

# The column literal distinguishes builders even if a different player
# count produces the same number of rows next game.
def dynamic_panel(field, cols):
    return f"""
int gv_{field};
void build{field}(){{
    int width;
    width={cols};
    libNtve_gf_ShowHideLeaderboard(gv_{field},true,PlayerGroupAll());
    BoardCreate(width,gv_count,StringExternal("{field}"),Color(100,100,100));
    BoardSetAnchor(BoardLastCreated(),c_anchorTopRight,0,0);
    gv_{field}=BoardLastCreated();
    if(PlayerStatus(1)==c_playerStatusActive){{
        BoardItemSetText(BoardLastCreated(),1,1,PlayerName(1));
    }}
    BoardMinimizeSetState(BoardLastCreated(),PlayerGroupAll(),true);
}}
"""

cohort="int gv_count;"+dynamic_panel("top",6)+dynamic_panel("round",3)
assert private_boards(cohort)=={"gv_top","gv_round"}
assert route_observers(cohort).count("UMSX_libNtve_gf_ShowHideLeaderboard(")==2
for bad in (cohort.replace("width=6","width=3"),
            cohort.replace("width=6;","width=6; Mutate(width);"),
            cohort.replace("width=6;","if(on){width=6;}"),
            cohort.replace("BoardSetAnchor(","Wait(1,0);BoardSetAnchor("),
            cohort.replace("BoardMinimizeSetState","Untracked"),
            cohort+"void libNtve_gf_ShowHideLeaderboard(int b,bool v,playergroup pg){}"):
    assert not private_boards(bad), bad
from ums_scenario.analysis.globals import ScriptState
names={"gv_top","gv_round"}
for private,expected in ((names,2),(set(),0)):
    state=ScriptState(include_names=names, private_include_names=private)
    code,report=generate(cohort,(),(),expanded=True,scripts=state)
    assert report.count("Private board slot.")==expected,report
    stream=list(tokens(code))
    verify_startup_bindings(stream,pairs(stream),report.splitlines())
print("PASS dynamic row counts, distinct fixed columns, private include and pre-binding anchor")

renamed=sample+"""
void Rename(){
    BoardSetName(gv_table,StringExternal("new"),Color(5,6,7));
    BoardItemSetBackgroundColor(gv_table,1,1,Color(10,20,30));
}
"""
assert private_boards(renamed)=={"gv_table"}
assert not private_boards(renamed.replace("gv_table,1,1,Color","gv_table,1,Color"))
assert not private_boards(renamed+"void BoardSetName(int id,text label,color tint){}")
for fn in ("BoardSetName","BoardItemSetBackgroundColor"):
    assert route_observers(renamed).count("UMSX_"+fn+"(")==1
print("PASS title and background mutation observers, invalid signatures and local shadows")
