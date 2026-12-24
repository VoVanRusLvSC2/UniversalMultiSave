"""Run actual generated Galaxy branches with a fresh engine register."""
import re
import quickjs
from ums_scenario.waits import wait_worker
from ums_scenario.compiler.unit_register import pin_unit

body="""// Actions
if (!runActions) {return true;}
UnitCreate(1,"Pod",0,1,null,0);
Wait(1.0, c_timeGame);
UnitGroupAdd(gv_selected,UnitLastCreated());
Wait(1.0, c_timeGame);
UnitKill(UnitLastCreated());
UnitCreate(1,"Pilot",0,1,UnitGetPosition(UnitLastCreated()),0);
UnitGroupAdd(gv_selected,UnitLastCreated());
return true;"""
worker, count, fields=wait_worker("gt_Show",body,1,"trigger gt_Show;")
assert count==2 and fields=={"unit":1}
assert worker.count("uwDataunit1[uwSlot]=uwLastUnit47;")==2
vm=quickjs.Context()
vm.eval("""
let active,cut,pc,uwStep=[],uwDeadline=[],uwDataunit1=[],gt_Show=1,last,gv_selected,trace;
function UMS_IsLoading(){return false;}
function UMSX_Held(){return false;}
function GameGetMissionTime(){return 0;}
function UMSW_Claim(){if(pc){uwStep[1]=pc;return 1;}return 0;}
function UMSW_Park(o,s){active=s;return 1;}
function UMSW_Sleep(slot){return active!==cut;}
function UnitCreate(n,type,a,p,where){last=type;trace.push(type+(where||""));}
function UnitLastCreated(){return last;}
function UnitGroupAdd(g,u){trace.push("add"+u);}
function UnitKill(u){trace.push("kill"+u);}
function UnitGetPosition(u){return "@"+u;}
""")
vm.eval(re.sub(r"(?m)^(\s*)(int|fixed|unit) ",r"\1let ",worker.replace("bool UMSW_Run1","function UMSW_Run1")))
for cut in [0,1,2]*100:
    vm.eval(f"trace=[];active=pc=0;cut={cut};UMSW_Run1();")
    if cut:
        vm.eval("last='foreign';pc=cut;cut=0;UMSW_Run1();")
    assert vm.eval("trace.join()")== "Pod,addPod,killPod,Pilot@Pod,addPilot"
print("PASS generated unit capture under a foreign last-created register x300, repeated waits, next producer")
w="Wait(1.0,c_timeGame);\n"
read="UnitKill(UnitLastCreated());"
for barrier in ["CreateOther();", "UnitCreate(1,\"Other\",0,1,null,0);","if (a) { DoStuff(); }"]:
    assert pin_unit(w+barrier+"\n"+read,"","")[1]==""
assert pin_unit(w+read,"","unit UnitLastCreated(){return null;}")[1]==""
print("PASS unit register excludes indirect effects, intervening constructors, branches and shadows")

from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_capture_routes
from ums_scenario.parser.lexer import tokens, pairs
def check(src):
    stream=list(tokens(src))
    return verify_capture_routes(stream,pairs(stream),["LastUnitContinuation\t1","CatalogProbe\t1"])
probe='void UMS_AutoSave(){UMSX_PrimeCatalog(c_gameCatalogUnit,"Test","Speed",1,1);}'
assert check(worker+probe)["LastUnitContinuation"]==1
for broken in [worker,worker.replace("[uwSlot]=uwLastUnit47;","[uwSlot]=null;")+probe]:
    try:
        check(broken)
    except ValueError:
        continue
    raise AssertionError("accepted missing capture")
print("PASS packed worker storage and catalog capture routes required for published claims")
