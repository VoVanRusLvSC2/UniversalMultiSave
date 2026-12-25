"""Only a proven, non-borrowing suffix can end a control handoff."""
from ums_scenario.frontend.recovery_ast import index

source = """
int gv_widget;
int gv_host;
bool Flag(int x){return x==1;}
bool Build(int slot){
    DialogControlCreate(gv_host,c_triggerControlTypeButton);
    gv_widget=DialogControlLastCreated();
    if(Flag(slot)){slot=3;}
    return true;
}
"""

def ready(script):
    facts = index(script)["widgets"]
    return any(facts["widgetOwners"][i][0].startswith("gv_widget") for i,*_ in facts["rawControls"])

assert ready(source)
for call in ("Unknown()", "DialogControlLastCreated()", "Flag(x)", "Wait(0.0,c_timeGame)"):
    assert not ready(source.replace("x==1",call+"==1")), call
assert not ready(source.replace("slot=3;", "slot=DialogControlLastCreated();"))
assert not ready(source.replace("return true;", "return DialogControlLastCreated()==1;"))
array = source.replace("int gv_widget;", "int[4] gv_widget;").replace("gv_widget=", "gv_widget[slot]=")
assert not ready(array)
assert ready(array.replace("if(Flag(slot)){slot=3;}","if(Flag(1)){return false;}"))
assert not ready(source.replace("DialogControlCreate(", "if(true){DialogControlCreate(").replace(
    "return true;", "} return DialogControlLastCreated()==1;"))
print("PASS cursor exit follows helper bodies, branches and dynamic indices")

# The previous cursor is still visible during evaluation of the new owner.
for kind in ("Pulldown","ListBox","EditBox"):
    next_control = "DialogControlCreate(gv_host,c_triggerControlType"+kind+");"
    body = array.replace("if(Flag(slot)){slot=3;}", next_control+
        "DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);")
    assert ready(body)
    assert not ready(body.replace(next_control,next_control.replace("gv_host","DialogControlLastCreated()")))
    assert not ready(body.replace(next_control,next_control.replace("gv_host","Unknown()")))
