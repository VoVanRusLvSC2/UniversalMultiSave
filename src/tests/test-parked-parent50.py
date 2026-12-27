"""Only dominated, typed parent reads may survive a delay via a broadcast array."""
from ums_scenario.compiler.parked_parent import pin
from ums_scenario.compiler.worker import wait_worker
from ums_scenario.compiler.frames import frame_io
import quickjs

actions="""
DialogCreate(180,120,c_anchorCenter,0,0,true);
group=PlayerGroupActive();
i=-1;
while(true){
    i=PlayerGroupNextPlayer(group,i);
    if(i<0){break;}
    gv_windows[i]=DialogLastCreated();
}
Wait(0.25,c_timeGame);
// 👀 Do not replace DialogLastCreated() in trivia.
DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel);
DialogCreate(90,60,c_anchorCenter,0,0,true);
DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
return true;
"""
body="""
playergroup group;
int i;
// Actions
if (!runActions) {return true;}
""" + actions
source="int[17] gv_windows;\nbool Start(bool testConds,bool runActions){"+body+"}"
patched,resume=pin(actions,source)
assert "DialogControlCreate(uwHost50,c_triggerControlTypeLabel)" in patched
assert "DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage)" in patched
assert "👀 Do not replace DialogLastCreated()" in patched
assert resume
for bad in (actions.replace("i=-1","i=0"), actions.replace("Wait(","Unknown();Wait("),
            actions.replace("Wait(","Wait(1,c_timeGame);Wait("),
            actions.replace("gv_windows[i]","gv_windows[1]"),
            actions.replace("0.25","GetDuration()")):
    assert not pin(bad,source)[1]
for bad in (source+"void Other(){gv_windows[2]=0;}",source.replace("int[17]","int[3]"),
            source+"void Wait(fixed t,int clock){}",source+"void Reset(){DialogDestroyAll();}",source+"void Reset(){DialogDestroyAll ();}"):
    assert not pin(actions,bad)[1]
worker, count, _ = wait_worker("gt_Start",body,1,source)
assert count==1 and worker.count("uwHost50=DialogLastCreated();")==1
assert worker.index("uwHost50=DialogLastCreated();")<worker.index("UMSW_Park(")
assert "DialogControlCreate(uwHost50,c_triggerControlTypeLabel)" in worker

runtime=frame_io({1:("gt_Start",worker,1,{})},0)
assert "owner==1 && UMSW50_Parent1()<=0" in runtime
assert "int UMSW50_Parent1();" in runtime
assert "uwHost50=UMSW50_Parent1();" in runtime
assert "DialogControlCreate(uwHost50," in pin("/* 👀 */"+actions,source)[0]
vm=quickjs.Context()
vm.eval("let gv_windows;"+resume.replace("int UMSW50_Parent1()", "function UMSW50_Parent1()")
        .replace("int seat=", "let seat=").replace("int selected=", "let selected=")
        +"function resolve(ids){gv_windows=ids;return UMSW50_Parent1();}")
assert vm.eval("resolve([0,44,0,44])")==44
assert vm.eval("resolve([0,44,99])")==0
assert vm.eval("resolve([0,0])")==0
assert vm.eval("(()=>{for(let n=1;n<=100;n++) if(resolve([0,n,n])!==n) return false; return true;})()")
print("PASS shared parent across waits, stale cells, replacement sessions and 100 rebindings")
