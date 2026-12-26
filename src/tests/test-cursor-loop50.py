"""Only a guaranteed first allocation can shield a later cursor read."""
from ums_scenario.frontend.recovery_ast import index


def proven(limit, start="1", before="", initializer=""):
    source = f"""
int gv_win;
int gv_pic;
int gv_other;
void Build(int count){{
    const int step=1;
    const int last={limit};
    int i;
    DialogControlCreate(gv_win,c_triggerControlTypeLabel);
    gv_pic=DialogControlLastCreated();
    i={start};
    for({initializer}; (step>=0 && i<=last) || (step<0 && i>=last); i+=step){{
        {before}
        DialogControlCreate(gv_win,c_triggerControlTypeButton);
        gv_other=DialogControlLastCreated();
    }}
    gv_other=DialogControlLastCreated();
}}
"""
    tree = index(source)
    assert not tree["errors"]
    w = tree["widgets"]
    return any(w["widgetOwners"][row[0]][0] == "gv_pic" for row in w["rawControls"])


assert proven("5")
assert proven("1")
assert not proven("0")
assert not proven("5", start="count")
assert not proven("5", before="gv_other=DialogControlLastCreated();")
assert not proven("5", initializer="i=10")


def helper_loop(helper, arg="gv_win", bounds="1, 4"):
    source = f"""
int gv_win;
int gv_pic;
void Make(int parent){{ {helper} }}
void Build(){{
    DialogControlCreate(gv_win,c_triggerControlTypeLabel);
    gv_pic=DialogControlLastCreated();
    IntLoopBegin({bounds});
    for(; !IntLoopDone(); IntLoopStep()){{
        Make({arg});
    }}
    IntLoopEnd();
}}
"""
    tree = index(source)
    assert not tree["errors"]
    facts = tree["widgets"]
    return any(facts["widgetOwners"][row[0]][0]=="gv_pic" for row in facts["rawControls"])


create = "DialogControlCreate(parent,c_triggerControlTypeImage);"
assert helper_loop(create)
assert not helper_loop(create, arg="DialogControlLastCreated()")
assert not helper_loop(create, bounds="3, 2")
assert not helper_loop("if(parent>0){"+create+"}")
assert not helper_loop("DialogControlLastCreated();"+create)
assert not helper_loop("Wait(1.0,c_timeGame);"+create)
assert not helper_loop("DialogControlCreate(parent,parent);")
print("PASS typed helper loop, cursor borrowing, empty range and conditional constructor")
