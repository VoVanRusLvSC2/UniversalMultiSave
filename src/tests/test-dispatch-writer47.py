from ums_scenario.frontend.recovery_ast import index
from ums_scenario.compiler.dispatch import emit, call

source = """
trigger[8] tasks;
int used;
trigger uxFirst;
trigger second;
void Add(trigger value){used+=1;tasks[used]=value;}
void Begin(){Add(uxFirst); Add(second); Add(null);}
"""
def targets(text):
    return dict(index(text)["state"]["dispatch"]).get("tasks")
assert targets(source)==["second","uxFirst"]
for bad in ["Add(Other());", "Add(tasks[1]);", "Register(Add);", "Add(uxFirst,second);"]:
    assert not targets(source+"void Extra(){"+bad+"}")
assert not targets(source.replace("used+=1;", "value=second;used+=1;"))
table=("tasks",(8,),targets(source))
code=emit(table)
assert "uxxValue==uxFirst" in code and "uxxId==1" in code
assert "UMS.VerifyError" in call(table,2) and "UMS.Block" in call(table,0)
print("PASS typed trigger-array writer tracks direct targets, rejecting argument mutation and indirect calls")

from ums_scenario.fields import generate
from ums_scenario.templates import Lifecycle
small=source.replace("tasks","gv_tasks").replace("uxFirst","gt_First").replace("second","gt_Second")
a,r=generate(small,[],[],expanded=True,lifecycle=Lifecycle())
assert "DispatchArray\ttrigger\tgv_tasks[i0]\t8 slots, 2 AST targets" in r
assert "UMS_RegisterTrigger(k,gv_tasks[i0])" not in a
assert "UMS_RegisterTrigger(k,gt_First)" in a
assert "UMS_RegisterTrigger(k,gt_Second)" in a
assert "gv_tasks[(uxPos/1)%8]=uxTarget" in a
assert a.count("Invalid trigger table gv_tasks")==3
a,r=generate(small+"void Other(){gv_tasks[2]=TriggerCreate(\"Different\");}",[],[],expanded=True,lifecycle=Lifecycle())
assert "DispatchArray" not in r and "Partial\ttrigger\tgv_tasks" in r
print("PASS small trigger alias arrays preserve membership with separate owner registration")

multi=small.replace("Add(trigger value)", "Add(string label,trigger value,bool enabled)") \
    .replace("Add(gt_First); Add(gt_Second); Add(null);",
             'Add(Name(),gt_First,true); Add("B",gt_Second,false); Add("C",null,true);')
a,r=generate(multi,[],[],expanded=True,lifecycle=Lifecycle())
assert "DispatchArray\ttrigger\tgv_tasks[i0]\t8 slots, 2 AST targets" in r
assert "Name()" not in a and "gv_tasks[(uxPos/1)%8]=uxTarget" in a
for extra in ['Add("x",Choose(),false);','Add("y",gt_First);','Pass(Add);','Add("x",gv_tasks[0],true);']:
    tree=index(multi+"void Extra(){"+extra+"}")
    assert "gv_tasks" not in dict(tree["state"]["dispatch"])
for change in ["value=gt_First;", "Leak(value);"]:
    assert not index(multi.replace("used+=1;",change+"used+=1;"))["state"]["dispatch"]
print("PASS dispatch tables honor the typed argument position across metadata, nulls and multiple calls")


from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_dispatch import check
row=next(line for line in r.splitlines() if line.startswith("DispatchArray\t"))
assert check(a,row)=={"slots":8,"targets":2,"cycles":100}
try:
    check(a.replace("uxBits=uxBits|uxBit","uxBits=uxBit"),row)
except ValueError:
    pass
else:
    raise AssertionError("Corrupt packed codec accepted")
print("PASS canonical packed codec round trip x100, alias remapping and missing mask rejection")
