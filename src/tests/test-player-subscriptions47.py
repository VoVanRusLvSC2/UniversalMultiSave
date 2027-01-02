"""Registration captures an evaluated player, independently of later group membership."""
from pathlib import Path
import re
import sys
import quickjs

from ums_scenario.frontend.recovery_ast import permanent_triggers, verify_worker
from ums_scenario.fields import generate
from ums_scenario.presentation import observed_calls

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_player_bindings, tokens, pairs

source = """
playergroup gv_team;
trigger gt_Shop;
bool Buy(bool testConds,bool runActions){ return true; }
void Listen() {
    gt_Shop=TriggerCreate("Buy");
    TriggerAddEventPlayerPropChange(gt_Shop,PlayerGroupPlayer(gv_team,1),c_playerPropMinerals);
    TriggerAddEventDialogControl(gt_Shop,PlayerGroupPlayer(PlayerGroupActive(),2),c_invalidDialogControlId,c_triggerControlEventTypeClick);
}
void InitMap(){ Listen(); }
void Rearrange(){ PlayerGroupAdd(gv_team,3); }
"""

def targets(src):
    result={}
    evidence=permanent_triggers(src,player_events=result)
    assert set(result)<=set(evidence)
    return result

assert not permanent_triggers(source)
assert targets(source)=={"gt_Shop":[["TriggerAddEventPlayerPropChange","gv_team","1"],
                                      ["TriggerAddEventDialogControl","PlayerGroupActive()","2"]]}
for changed in [
    source.replace("gv_team,1","gv_team,Pick()"),
    source.replace("gv_team,1","gv_team,0"),
    source.replace("gv_team,1","gv_team,1,1"),
    source.replace("playergroup gv_team;","int gv_team;"),
    source.replace("void Listen()","void Listen(playergroup gv_team)"),
    source.replace("c_invalidDialogControlId","7"),
    source.replace("PlayerGroupActive()","GetGroup()"),
    source.replace("Listen();","Listen();Listen();"),
    source.replace("void Rearrange(){","void Rearrange(){TriggerDestroy(gt_Shop);"),
    source.replace("gt_Shop=TriggerCreate", "TriggerAddEventMapInit(gt_Shop);gt_Shop=TriggerCreate"),
    source+"int PlayerGroupPlayer(playergroup g,int i){return i;}",
    source+"playergroup PlayerGroupActive(){return null;}",
    source+"void f(funcref<Buy> PlayerGroupPlayer){}",
    source+"void g(){Store(gt_Shop);}",
]:
    assert not targets(changed),changed
print("PASS player event AST requires a stable handler, direct selector, exact wildcard and non-shadowed native")

adapter,report=generate(source,(),(),expanded=True)
verify_worker(adapter)
assert "PlayerBinding\tgt_Shop\tBuy\t" in report and "Supported\ttrigger\tgt_Shop" in report
compiled=observed_calls(source)+adapter
def audit(script):
    stream=list(tokens(script))
    return verify_player_bindings(stream,pairs(stream),report.splitlines())

assert audit(compiled)==2
for old,new in [
    ("UMSX_TriggerAddEventDialogControl","TriggerAddEventDialogControl"),
    ("PlayerGroupActive(),2","PlayerGroupActive(),1"),
    ("gv_team,1","gv_foreign,1"),
    ('UMSX_PlayerEventSnapshot(k,gt_Shop,"Buy",2,false)','true'),
    ('UMSX_PlayerEventSnapshot(k,gt_Shop,"Buy",2,true)','UMSX_PlayerEventSnapshot(k,gt_Shop,"Buy",1,true)'),
]:
    assert old in compiled
    try:
        audit(compiled.replace(old,new))
    except ValueError as exc:
        assert "player event" in str(exc)
    else:
        raise AssertionError(old)
print("PASS packed player subscription proof rejects altered group, slot, wrapper, count and missing preflight")

# Native Expanded can mix a sampled group member and an event-context read.
# Exercise the independent packed check using the same two-slot transfer.
def check_context(event, filters, changed):
    claim = next(line for line in report.splitlines() if line.startswith("PlayerBinding\t"))
    rows = [claim.split(";")[0] + ";" + event + ",EventPlayer()," + filters]
    registration = "UMSX_" + event + "(gt_Shop,EventPlayer()," + filters.replace("|", ",") + ");"
    script = re.sub(r"UMSX_TriggerAddEventDialogControl\(gt_Shop,[^;]*;", lambda _: registration, compiled)
    def verify(text):
        stream = list(tokens(text))
        return verify_player_bindings(stream, pairs(stream), rows)
    assert verify(script) == 2
    for replacement in [
        registration.replace("EventPlayer()", "1"),
        registration.replace("UMSX_", ""),
        registration.replace(filters.replace("|", ","), changed),
        registration * 2,
    ]:
        try:
            verify(script.replace(registration, replacement))
        except ValueError as exc:
            assert "player event" in str(exc)
        else:
            raise AssertionError(replacement)

check_context("TriggerAddEventKeyPressed", "c_keyB|true|0|1|0", "c_keyB,true,0,0,1")
check_context("TriggerAddEventPlayerEffectUsed", '"Heal"', '"Damage"')
check_context("TriggerAddEventPlayerPropChange", "c_playerPropMinerals", "0")
print("PASS mixed player selectors preserve ordered key, effect and property filters")

from tempfile import TemporaryDirectory
from check_unit_events import game_source
with TemporaryDirectory() as work:
    root=Path(work)
    (root/"Base.SC2Data").mkdir()
    script=root/"Base.SC2Data/UMSMapSource.galaxy"
    (root/"MapScript.galaxy").write_text('// include "UMSMapSource"\ninclude "UMSMapSource"\n'+adapter,encoding="utf8")
    script.write_text(observed_calls(source),encoding="utf8")
    assert audit(game_source(root))==2
    script.write_text(source,encoding="utf8")
    try:
        audit(game_source(root))
    except ValueError as exc:
        assert "player event" in str(exc)
    else:
        raise AssertionError("unobserved registration in include")
print("PASS player event inspection resolves the emitted map include and rejects native calls left inside it")

from tracked_source import tracked_source
tracked=tracked_source()
body=tracked[tracked.index("void UMSX_RecordPlayerEvent"):tracked.index("// A private anonymous shape")]
body=re.sub(r"(?m)^(?:void|bool) (UMSX_\w+)\(([^)]*)\)",lambda m:
    "function "+m[1]+"("+",".join(p.split()[-1] for p in m[2].split(","))+")",body)
body=re.sub(r"(?m)^    (?:int|string) ","    let ",body)
ctx=quickjs.Context()
ctx.eval("""
let db={},bank={},calls=[],c_maxPlayers=16,c_invalidDialogControlId=0;
let libA55E0401_gv_ums_route=Array.from({length:16},(_,i)=>i);
function TriggerGetFunction(t){return t.callback;}
function DataTableValueExists(_,k){return k in db;}
function DataTableGetInt(_,k){return db[k];}
function DataTableSetInt(_,k,v){db[k]=v;}
const DataTableGetTrigger=DataTableGetInt,DataTableSetTrigger=DataTableSetInt;
const IntToString=String,StringToInt=Number;
function UMS_SaveString(k,v){bank[k]=v;}
function UMS_LoadString(k){return bank[k]??"";}
function TriggerAddEventPlayerPropChange(...args){calls.push(args);}
function TriggerAddEventDialogControl(...args){calls.push(args);}
function check(b){if(!b)throw Error('assert');}
"""+body+"""
function register(a,b){
    let t={callback:'Buy'};
    UMSX_TriggerAddEventPlayerPropChange(t,a,9);
    UMSX_TriggerAddEventDialogControl(t,b,0,6);
    return t;
}
function io(t,save=false){return UMSX_PlayerEventSnapshot("B",t,"Buy",2,save);}
for(let i=0;i<100;i++){
    let t=register(3,5);
    check(io(t,true) && bank.BListen0==="3" && bank.BListen1==="5");
    check(io(t) && io(t));
    check(!io(register(5,3)) && !io(t));
    let n=register(3,5);
    check(io(n));
    libA55E0401_gv_ums_route[3]=4;
    check(!io(n) && io(register(4,5)));
    libA55E0401_gv_ums_route[3]=3;
}
check(calls.length===800 && calls[0][1]===3 && calls[0][2]===9 && calls[1][1]===5 && calls[1][3]===6);
let t=register(-1,0);
check(io(t,true) && io(t));
delete bank.BListen1;check(!io(t));
bank.BListen1="00";check(!io(t));
bank.BListen1="0";check(io(t));
delete db["UMS.playerEvent.Buy.1"];check(!io(t) && !io(t,true));
t=register(3,5);
UMSX_TriggerAddEventPlayerPropChange(t,3,9);
check(!io(t,true));
""")
print("PASS player event journal x100, same and fresh sessions, remap, owner, zero, wildcard, missing and extra bindings")
