"""Execute the generated worker before, inside and after native skipping."""
import re
import quickjs
from ums_scenario.waits import wait_worker

body = """// Actions
if (!runActions) {return true;}
Wait(1.0, c_timeGame);
TriggerSkippableBegin(GetAudience(), GetCount(), gt_Skip, true, false);
Wait(2.0, c_timeGame);
TriggerSkippableEnd();
Wait(3.0, c_timeGame);
Award();
return true;"""
worker, count, fields = wait_worker("gt_Show", body, 1, "trigger gt_Show; trigger gt_Skip;")
assert count == 3 and fields == {"playergroup":1, "bool":3, "trigger":1, "int":1}
vm = quickjs.Context()
vm.eval("""
let gt_Show=1,gt_Skip=7,uwStep=[],uwDeadline=[],uwDataplayergroup1=[],uwDatatrigger1=[],
    uwDataint1=[],uwDatabool1=[],uwDatabool2=[],uwDatabool3=[],scope=null,
    pc,cut,active,awards,starts,reads,group;
function UMS_IsLoading(){return false;}
function UMSX_Held(){return false;}
function GameGetMissionTime(){return 0;}
function UMSW_Claim(){if(pc){uwStep[1]=pc;return 1;}return 0;}
function UMSW_Park(o,s){active=s;return 1;}
function UMSW_Sleep(slot){
  if((!!scope)!==((pc||active)===2)) throw Error("scope timing");
  pc=0;
  return !cut || active!==cut;
}
function GetAudience(){reads++;return group;}
function GetCount(){reads++;return 1;}
function PlayerGroupCopy(g){return g.slice();}
function TriggerSkippableBegin(g,n,t,a,b){
  if(scope || g.join()!=="1,2" || n!==1 || t!==7 || !a || b) throw Error("scope arguments");
  scope=g;starts++;
}
function TriggerSkippableEnd(){if(!scope)throw Error("missing scope");scope=null;}
function Award(){awards++;}
""")
vm.eval(re.sub(r"(?m)^(\s*)(int|bool|fixed|trigger|playergroup) ", r"\1let ",
               worker.replace("bool UMSW_Run1", "function UMSW_Run1")))
for cut in [1,2,3]*100:
    vm.eval(f"pc=active=awards=starts=reads=0;group=[1,2];cut={cut};UMSW_Run1();")
    assert vm.eval("awards===0")
    vm.eval("scope=null;if(cut>=2)group.push(3);pc=cut;cut=0;UMSW_Run1();")
    assert vm.eval(f"awards===1 && reads===2 && !scope && starts==={1+(cut==2)}")
print("PASS skip audience and callback restored only inside active scope, single award x300")
