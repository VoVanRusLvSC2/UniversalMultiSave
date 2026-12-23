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
