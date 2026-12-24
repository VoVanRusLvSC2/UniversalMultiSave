from ums_scenario.waits import wait_worker
from ums_scenario.compiler.frames import frame_io
code="int gv_panel; int gv_buy; trigger gt_Buy;"
body="""// Actions
if (!runActions) {return true;}
DialogCreate(1280, 1020, c_anchorCenter, 0, 0, true);
Wait(0.0, c_timeGame);
gv_panel = DialogLastCreated();
DialogControlCreate(gv_panel, c_triggerControlTypeImage);
Wait(0.0, c_timeGame);
gv_buy = DialogControlLastCreated();
return true;"""
worker,count,fields=wait_worker("gt_Buy",body,1,code)

import re
import quickjs

assert count==2 and worker.count("uwHandoffResume=true;")==2
runtime=frame_io({1:("gt_Buy",worker,count,fields)},[])
assert "UMSW_DiscardUnbound();" in runtime and "uwSerial[i]+=1; uwHandoff[i]=0;" in runtime
for shadow in ["void DialogCreate(){}", "void Wait(){}", "void Delete(){DialogDestroy(gv_panel);}"]:
    assert "uwHandoff" not in wait_worker("gt_Buy",body,1,code+shadow)[0]
for original, change in [("1280","Award()"),("c_anchorCenter","Compute()"),("1020","localWidth")]:
    altered=wait_worker("gt_Buy",body.replace(original,change),1,code)[0]
    assert altered.count("uwHandoffResume=true;")==1
assert wait_worker("gt_Buy",body,1,code+"int c_anchorCenter;")[0].count("uwHandoffResume=true;")==1
assert wait_worker("gt_Buy",body.replace("c_anchorCenter","c_unknown"),1,code)[0].count("uwHandoffResume=true;")==1
for interval in ["1.0","0.1"]:
    assert "uwHandoff" not in wait_worker("gt_Buy",body.replace("Wait(0.0","Wait("+interval),1,code)[0]
vm=quickjs.Context()
vm.eval("""
let gv_panel=0,gv_buy=0,gt_Buy=1,uwStep=[],uwDeadline=[],uwHandoff=[],uwHandoffChild=[];
let pc=0,cut=0,active=0,seq=0,ui=new Set(),c_anchorCenter=1,c_triggerControlTypeImage=2;
function UMS_IsLoading(){return false;}
function UMSX_Held(){return false;}
function GameGetMissionTime(){return 0;}
function UMSW_Claim(){if(pc){uwStep[1]=pc;return 1;}return 0;}
function UMSW_Park(o,s){active=s;return 1;}
function UMSW_Sleep(slot){return !cut || active!==cut;}
function DialogCreate(){ui.add(++seq);return seq;}
function DialogControlCreate(parent){if(!ui.has(parent))throw Error("wrong parent");return DialogCreate();}
function DialogLastCreated(){return pc===1?919:seq;}
function DialogControlLastCreated(){return pc===2?929:seq;}
function DialogDestroy(id){if(!ui.delete(id))throw Error("double dispose");}
function DialogControlDestroy(id){DialogDestroy(id);}
""")
def install(src):
    vm.eval(re.sub(r"(?m)^(\s*)(int|bool|fixed) ",r"\1let ",src.replace("bool UMSW_Run1","function UMSW_Run1").replace("void UMSW_DiscardUnbound","function UMSW_DiscardUnbound")))
install(worker)
install(re.search(r"void UMSW_DiscardUnbound\(\) \{.*?\n\}",runtime,re.S)[0])
for cut in [0,1,2]*100:
    vm.eval(f"pc=0;active=0;gv_panel=0;gv_buy=0;ui.clear();cut={cut};UMSW_Run1();")
    if cut:
        assert vm.eval("uwHandoff[1]===seq")
        vm.eval(f"UMSW_DiscardUnbound();pc={cut};cut=0;UMSW_Run1();")
    assert vm.eval("ui.size===2 && ui.has(gv_panel) && ui.has(gv_buy) && gv_panel!==gv_buy && !uwHandoff[1]")
print("PASS native UI handoff on both sides of zero ticks x100 with foreign LastCreated and no duplicate objects")

for kind,args in [("Button",'StringToText("Buy"), StringExternal("Tip"), ""'),("Label",'StringExternal("Name"), Color(1,2,3), false, 1')]:
 fn="libNtve_gf_CreateDialogItem"+kind
 source="// Variable Declarations\nint lv_x;\n"+body.replace("DialogControlCreate(gv_panel, c_triggerControlTypeImage)",f"lv_x = 42;\n{fn}(gv_panel, 100, 30, c_anchorCenter, lv_x, 5, {args})")
 w,n,f=wait_worker("gt_Buy",source,1,code)
 assert n==2 and f=={"int":1} and w.count("uwHandoffResume=true;")==2
 assert "uwDataint1[uwSlot]=lv_x;" in w and w.index("lv_x=uwDataint1[uwSlot];") < w.index(fn+"(")
 for bad in [source.replace("lv_x, 5","Award(), 5"),source.replace("StringExternal(","Award(")]:
    assert wait_worker("gt_Buy",bad,1,code)[0].count("uwHandoffResume=true;")==1

from unittest.mock import patch
from ums_scenario.compiler.locals import shared_slots
lines={i:i for i in range(1,513)}
with patch("ums_scenario.compiler.locals.live_after_wait",
           side_effect=lambda a,out:out.update({i:set() for i in lines})):
    _,sizes,active=shared_slots([("lv_x","uwDataint1"),("lv_y","uwDataint2")],
                                {"int":2},"",lines,512,{7:{"lv_x","lv_y"}})
assert sizes=={"int":2} and {v for v,_ in active[7]}=={"lv_x","lv_y"}
assert all(v=="0" for pc in lines if pc!=7 for v,_ in active[pc])
print("PASS library UI arguments survive last lexical use and shared frame allocation")

position="DialogControlSetPosition(DialogControlLastCreated(), PlayerGroupAll(), c_anchorCenter, 45, 70);"
positioned=body.replace("gv_buy =",position+"\ngv_buy =")
worker,_,_=wait_worker("gt_Buy",positioned,1,code)
assert "DialogControlSetPosition(uwHandoffNew," in worker
assert worker.count("uwHandoffResume=true;")==2
assert wait_worker("gt_Buy",positioned.replace("45,","Earn(),"),1,code)[0].count("uwHandoffResume=true;")==1
vm.eval("""
let positionedId;
function PlayerGroupAll(){return 1;}
function DialogControlSetPosition(id,players,anchor,x,y){
  if(!ui.has(id)||x!==45||y!==70)throw Error("foreign control");
  positionedId=id;
}
""")
install(worker)
for cut in [0,2]*100:
    vm.eval(f"pc=0;active=0;gv_panel=0;gv_buy=0;ui.clear();cut={cut};UMSW_Run1();")
    if cut:
        vm.eval("UMSW_DiscardUnbound();pc=2;cut=0;UMSW_Run1();")
    assert vm.eval("positionedId===gv_buy && ui.size===2")
print("PASS intermediate position setter uses the actual resumed control before global assignment")

arrays="int[16] gv_panel; int[16] gv_buy; trigger gt_Buy;"
indexed="// Variable Declarations\nint lv_i;\n"+body.replace("DialogCreate(","lv_i=3;\nDialogCreate(").replace("gv_panel","gv_panel[lv_i]").replace("gv_buy","gv_buy[lv_i]")
worker,_,_=wait_worker("gt_Buy",indexed,1,arrays)
assert worker.count("uwHandoffResume=true;")==2
assert "gv_buy[lv_i]=uwHandoffNew;" in worker
assert "uwDataint1[uwSlot]=lv_i;" in worker
assert "uwHandoffResume" not in wait_worker("gt_Buy",indexed,1,code)[0]
assert "uwHandoffResume" not in wait_worker("gt_Buy",indexed.replace("[lv_i]","[Select()]"),1,arrays)[0]
print("PASS indexed dialog handoffs retain a typed local index and reject dynamic subscripts")

install(worker)
vm.eval("let uwDataint1=[];")
for cut in [1,2]*100:
    vm.eval(f"pc=0;active=0;gv_panel=[812];gv_buy=[813];ui.clear();cut={cut};UMSW_Run1();")
    assert vm.eval("uwDataint1[1]===3")
    vm.eval(f"UMSW_DiscardUnbound();pc={cut};cut=0;UMSW_Run1();")
    assert vm.eval("ui.size===2 && ui.has(gv_panel[3]) && ui.has(gv_buy[3])")
    assert vm.eval("gv_panel[0]===812 && gv_buy[0]===813")
print("PASS restoring indexed controls on either side of the yield leaves unrelated slots intact")

caption='(StringToText("Cost ") + IntToText(gv_cost[0]))'
dynamic=source.replace('StringExternal("Name")',caption)
worker,count,fields=wait_worker("gt_Buy",dynamic,1,code+"int[2] gv_cost;")
assert worker.count("IntToText(gv_cost[0])")==1
assert "uwHandoffText=uwDatatext1[uwSlot];" in worker
assert "uwDatatext1[uwSlot]=uwHandoffText;" in worker
runtime=frame_io({1:("gt_Buy",worker,count,fields)},[])
assert "UMS_SaveText(k,uwDatatext1[i]);" in runtime
assert "uwDatatext1[i]=UMS_LoadText(k);" in runtime
assert "uwHandoffText" not in wait_worker("gt_Buy",dynamic.replace("gv_cost[0]","Award()"),1,code)[0]
print("PASS computed label caption evaluated once and persisted as localized frame text")

vm.eval("""
let gv_cost=[17],uwDatatext1=[],captionSeen;
function StringToText(s){return s;}
function IntToText(n){return String(n);}
function Color(r,g,b){return 1;}
function libNtve_gf_CreateDialogItemLabel(panel,w,h,a,x,y,label){
 captionSeen=label;
 return DialogControlCreate(panel);
}
""")
install(worker.replace("text uwHandoffText","let uwHandoffText"))
vm.eval("pc=0;active=0;gv_panel=0;gv_buy=0;ui.clear();cut=2;UMSW_Run1();")
vm.eval("UMSW_DiscardUnbound();gv_cost[0]=99;captionSeen=null;pc=2;cut=0;UMSW_Run1();")
assert vm.eval('captionSeen==="Cost 17" && ui.has(gv_buy)')
print("PASS resumed caption uses the price at capture even if the global later changed")

# Project nested cells independently, retaining the local index in the frame.
matrix=arrays.replace("[16]","[3][16]")
nested=indexed.replace("[lv_i]","[2][lv_i]")
worker,_,_=wait_worker("gt_Buy",nested,1,matrix)
assert worker.count("uwHandoffResume=true;")==2
assert "gv_buy[2][lv_i]=uwHandoffNew;" in worker
install(worker)
for cut in [1,2]*100:
    vm.eval(f"pc=0;active=0;gv_panel=[[812],[],[]];gv_buy=[[813],[],[]];ui.clear();cut={cut};UMSW_Run1();")
    vm.eval(f"UMSW_DiscardUnbound();pc={cut};cut=0;UMSW_Run1();")
    assert vm.eval("ui.size===2 && ui.has(gv_panel[2][3]) && ui.has(gv_buy[2][3]) && gv_panel[0][0]===812 && gv_buy[0][0]===813")
for bad in ["[3][lv_i]","[lv_i]","[2][16]","[-1][lv_i]","[2][Select()]","[2][lv_i+1]"]:
    assert "uwHandoffResume" not in wait_worker("gt_Buy",nested.replace("[2][lv_i]",bad),1,matrix)[0],bad
fixed=body.replace("gv_panel","gv_panel[0]").replace("gv_buy","gv_buy[15]")
assert wait_worker("gt_Buy",fixed,1,arrays)[0].count("uwHandoffResume=true;")==2
print("PASS nested UI handoff x100 for both waits, bounded literal cells, local indices and untouched siblings")

for zero in ["0.000", "(0.0)", "((0))"]:
    assert wait_worker("gt_Buy",body.replace("Wait(0.0","Wait("+zero),1,code)[0].count("uwHandoffResume=true;")==2
for unknown in ["0.01", "NextTick()", "0.0+time"]:
    assert "uwHandoffResume" not in wait_worker("gt_Buy",body.replace("Wait(0.0","Wait("+unknown),1,code)[0]
print("PASS AST zero-delay handoff accepts parenthesized literal zero and rejects computed delays")
