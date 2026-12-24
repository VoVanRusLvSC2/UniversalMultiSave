"""Exercise emitted Galaxy worker control flow with a fresh ping register."""
import re
import quickjs

from ums_scenario.compiler.marker_wait import marker_resume
from ums_scenario.waits import wait_worker
from ums_scenario.parser.statements import parse,canonical

actions="""
libNtve_gf_CreatePingFacingAngle(PlayerGroupAll(),"Simple",Point(0,0),null,0.0,270.0);
gv_marker=PingLastCreated();
do {
    Wait(0.1,c_timeGame);
    PingSetPosition(PingLastCreated(),Point(3,4));
} while (false);
return true;
"""
guard="// Actions\nif (!runActions) {return true;}\n"
def run(src,markers=("gv_marker",)):
    return wait_worker("gt_A",guard+src,1,markers=markers)[0]
assert "uwMarkerResume" not in run(actions,())
assert "uwMarkerResume" in run(actions)
for unsafe in [actions.replace("Wait(","if (true) { Wait(").replace("Game);","Game); }"),
               actions.replace("Wait(","PingCreate();Wait("),
               actions.replace("do {","gv_marker=0;do {"),
               actions.replace("PingSetPosition","PingDestroyAll();PingSetPosition"),
               actions.replace("gv_marker=","gv_other=")]:
    assert not marker_resume(unsafe,["gv_marker"])[1]
assert marker_resume('/* 🟢 */'+actions,["gv_marker"])[1]
assert "else {" in list(canonical(parse("do {if (a){return true;} else {return false;}} while (x);")))
print("PASS AST delayed marker proof rejects alternate writers and conditional waits, do/else lowering")

def simulation(worker):
    vm=quickjs.Context()
    body=re.sub(r"\b(?:int|fixed|bool) ","let ",worker.replace("bool UMSW_Run1","function UMSW_Run1"))
    vm.eval("""
let restored=0, uwStep=[0,1], uwDeadline=[0,0], c_timeGame=1, gt_A=1;
let gv_marker=0, register=7, calls=[],created=0;
function UMS_IsLoading(){return false;}
function UMSX_Held(){return false;}
function UMSW_Claim(){return restored;}
function UMSW_Park(){return 1;}
function UMSW_Sleep(){register=777;return true;}
function GameGetMissionTime(){return 10;}
function Point(x,y){return x+y;}
function PlayerGroupAll(){return 1;}
function libNtve_gf_CreatePingFacingAngle(){created++;register=23;}
function PingLastCreated(){return register;}
function PingSetPosition(id,pos){calls.push([id,pos]);}
"""+body)
    return vm
vm=simulation(run(actions))
assert vm.eval("UMSW_Run1();created===1 && calls[0][0]===777")
vm.eval("restored=1; calls=[];")
for i in range(100):
    assert vm.eval(f"gv_marker={i+100}; UMSW_Run1(); calls[{i}][0]===gv_marker && calls[{i}][1]===7")
assert vm.eval("gv_marker=0;UMSW_Run1();created===1 && calls.length===100")
vm=simulation(run("Wait(1,c_timeGame);"+actions))
assert vm.eval("restored=1;UMSW_Run1();created===1 && calls[0][0]===777")
print("PASS marker rebind x100, fresh native behavior, absent marker and earlier suspension")
