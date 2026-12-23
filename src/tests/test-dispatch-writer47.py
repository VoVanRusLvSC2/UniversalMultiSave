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
