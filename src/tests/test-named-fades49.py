"""A new constructor must take the cursor before any implicit read."""
from ums_scenario.frontend.recovery_ast import index


def tracked(body):
    facts = index(body)["widgets"]
    return any(facts["widgetOwners"][i][0] == "gv_items[]" for i, *_ in facts["rawControls"])


source = """
int[4] gv_items;
int host;
void Build(){
    DialogControlCreate(host,c_triggerControlTypeButton);
    gv_items[3]=DialogControlLastCreated();
    DialogControlFadeTransparency(gv_items[1],PlayerGroupAll(),0.0,100.0);
    Wait(0.2,c_timeGame);
    DialogControlFadeTransparency(gv_items[2],PlayerGroupAll(),0.7,0.0);
    DialogControlCreate(host,c_triggerControlTypeLabel);
}
"""
assert tracked(source)
for old, new in (
    ("gv_items[2]", "DialogControlLastCreated()"),
    ("gv_items[2]", "gv_items[Next()]"),
    ("0.2", "Delay()"),
    ("Wait", "CustomWait"),
    ("host,c_triggerControlTypeLabel", "DialogControlLastCreated(),c_triggerControlTypeLabel"),
    ("DialogControlCreate(host,c_triggerControlTypeLabel);", ""),
):
    assert not tracked(source.replace(old, new)), new
print("PASS named fades and cursor replacement")

wrapper = """
trigger pending = null;
int slot;
void Run(int index){
    slot=index;
    if(pending==null){pending=TriggerCreate("Worker");}
    TriggerExecute(pending,false,false);
}
bool Worker(bool test,bool run){
    int selected=slot;
    DialogControlFadeTransparency(gv_items[selected],PlayerGroupAll(),0.5,0.0);
    DialogControlSetPosition(gv_items[selected],PlayerGroupAll(),c_anchorCenter,1,2);
    return true;
}
"""
series = source[:source.index("    DialogControlFade")] + """
    Run(1);
    Wait(0.1,c_timeGame);
    Run(2);
    DialogControlCreate(host,c_triggerControlTypeLabel);
}
""" + wrapper


def dependencies(body):
    return [set(names) for _, names in index(body)["widgets"]["dispatchControls"]]


assert dependencies(series) == [{"Run", "pending", "Worker"}]
for old, new in (
    ("slot=index", "slot=DialogControlLastCreated()"),
    ("gv_items[selected]", "DialogControlLastCreated()"),
    ("Run(2)", "Run(DialogControlLastCreated())"),
    ("int selected=slot;", "int selected=slot; Wait(0.0,c_timeGame);"),
    ("TriggerExecute", "TriggerDestroy(pending); TriggerExecute"),
):
    assert not dependencies(series.replace(old, new)), new
print("PASS private dispatch excludes cursor consumers")

motion=source[:source.index("    DialogControlFade")]+"""
    Move();
    DialogControlCreate(host,c_triggerControlTypeLabel);
    return;
}
trigger pending=null;
void Move(){
    if(pending==null){pending=TriggerCreate("Worker");}
    TriggerExecute(pending,false,false);
}
bool Worker(bool test,bool run){
    int x;
    while(true){
        DialogControlSetPosition(gv_items[3],PlayerGroupActive(),c_anchorTopLeft,x,0);
        x+=1;
        Wait(0.0625,c_timeGame);
    }
    return true;
}
"""
assert dependencies(motion)==[{"Move","pending","Worker"}]
assert dependencies(motion.replace("int[4] gv_items","int gv_items").replace("gv_items[3]","gv_items"))==[{"Move","pending","Worker"}]
for old,new in (("x,0","DialogControlLastCreated(),0"),("x+=1","Other()"),
                ("0.0625","Delay()"),("Move();","Move();Wait(0.0,c_timeGame);"),
                ("host,c_triggerControlTypeLabel","DialogControlLastCreated(),c_triggerControlTypeLabel")):
    assert not dependencies(motion.replace(old,new)),new
print("PASS asynchronous motion requires an independent worker and a new caller-side constructor")
