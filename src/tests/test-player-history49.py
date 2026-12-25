from ums_scenario.compiler.displaced import Handoffs
from ums_scenario.fields import generate
from ums_scenario.waits import wait_worker
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import tokens, pairs
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_player_images import verify_player_images

def build(text):
    state=ScriptState()
    worker=wait_worker("gt_open",text.split("runActions){")[1].split("\n}")[0],1,text,
                       staging={},staged_bindings=state.staged_bindings)[0]
    handoffs=Handoffs(text,worker)
    code,report=generate(text,(),(),expanded=True,transformed=worker,scripts=state,handoffs=handoffs)
    return handoffs.workers()+"\n"+code,report

source="""int gv_windows;
int gv_badges;
trigger gt_open;
bool gt_open_Func(bool testConds,bool runActions){
    // Automatic Variable Declarations
    playergroup group;
    int seat;
    // Actions
    if (!runActions) {return true;}
    group = PlayerGroupActive();
    seat = -1;
    while (true) {
        seat = PlayerGroupNextPlayer(group, seat);
        if (seat < 0) { break; }
        Wait(1.0, c_timeGame);
        DialogCreate(300,100,c_anchorCenter,0,-12,true);
        Wait(0.0, c_timeGame);
        gv_windows = DialogLastCreated();
        DialogControlCreate(gv_windows, c_triggerControlTypeImage);
        Wait(0.0, c_timeGame);
        gv_badges = DialogControlLastCreated();
        Wait(0.0, c_timeGame);
        DialogControlSetSize(gv_badges, PlayerGroupAll(), 300, 100);
        DialogSetImageVisible(gv_windows, false);
        DialogSetVisible(gv_windows, PlayerGroupAll(), true);
    }
    return true;
}
void gt_open_Init(){
    gt_open=TriggerCreate("gt_open_Func");
    TriggerAddEventMapInit(gt_open);
}
void InitTriggers(){gt_open_Init();}
void InitMap(){InitTriggers();}
"""
code,report=build(source)

def verify(script):
    stream=list(tokens(script))
    return verify_player_images(stream,pairs(stream),report.splitlines())

assert not index(code)["errors"]
from ums_scenario.analysis.actions import route_observers
code=route_observers(code)
assert verify(code)==1
assert report.count("PlayerHead49\t")==2
from ums_scenario.compiler.player_history import head, storage
from ums_scenario.presentation import binding_key
from widget_vm48 import install
import quickjs

panel=storage("gv_windows","Dialog")+"[i0]"
key=binding_key(panel,"Dialog")
for before,after in [("gv_windows=uwHandoffNew;", "gv_windows=uwHandoffNew;"+panel[:-4]+"[0]=1;"),(panel[:-4]+"[seat]",panel[:-4]+"[0]"),("headIndex=last+3","headIndex=last+2"),
                     ("(2)) { return false; }","(1)) { return false; }")]:
    broken=code.replace(before,after,1)
    assert broken!=code
    try:
        verify(broken)
    except ValueError:
        pass
    else:
        raise AssertionError(before)

assert "PlayerHead49" not in build(source.replace("DialogSetImageVisible(", "Unknown(gv_badges); DialogSetImageVisible("))[1]

vm=quickjs.Context()
vm.eval("""
let bank={},errors=[],gv_windows=0,gv_badges=-1;
const IntToString=String,c_invalidDialogId=-1,c_invalidDialogControlId=-1;
function UMS_LoadInt(k){return bank[k]||0;}
function UMS_SaveInt(k,v){bank[k]=v;}
function DataTableSetString(_,k,v){errors.push(v);}
function check(ok){if(!ok) throw Error(JSON.stringify(errors));}
""")
for field,kind,label in [("gv_windows","Dialog","windows"),("gv_badges","Control","badges")]:
    vm.eval(f"let {storage(field,kind)}=Array(16).fill(0),{label}={storage(field,kind)};")
    install(vm,head(field,kind,panel))
    vm.eval(f"let {label}Phase=UMSF49_Head{binding_key(field,kind)};")
vm.eval("""
function both(phase){return windowsPhase(phase)&&badgesPhase(phase);}
for(let i=0;i<16;++i) bank['@key_'+i+'Stage48']=1;
check(both(0)&&both(1));
gv_windows=15;gv_badges=21;
check(both(2)&&gv_windows===0&&gv_badges===-1);
bank['@key_1Stage48']=3;
bank['@key_3Stage48']=2;
windows[1]=10;
windows[3]=gv_windows=11;
badges[1]=gv_badges=20;
check(both(0));
for(let i=0;i<100;++i){
    gv_windows=gv_badges=999;
    windows[3]=100+i;
    badges[1]=300+i;
    check(both(1)&&gv_windows===999&&gv_badges===999);
    check(both(2)&&gv_windows===100+i&&gv_badges===300+i);
    badges[3]=gv_badges=400+i;
    check(!badges.includes(999));
    badges[3]=0;
}
check(!errors.length);
check(!badgesPhase(0));
bank['@key_3Stage48']=3;
check(!badgesPhase(1));
bank['@key_3Stage48']=0;
check(!windowsPhase(1));
""".replace("@key",key))
