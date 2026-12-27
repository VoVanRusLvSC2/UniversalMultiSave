"""Only a guaranteed first allocation can retire a published control cursor."""
from ums_scenario.frontend.recovery_ast import index

source = """
int gv_win;
int[9] gv_items;
void Place(int w,int x){ DialogControlCreate(w,c_triggerControlTypeImage); }
void Build(){
    int last;
    int step;
    int i;
    int x;
    int y;
    int slot;
    DialogCreate(500,400,c_anchorCenter,0,0,true);
    gv_win=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    gv_items[2]=DialogControlLastCreated();
    last=4;
    step=1;
    i=1;
    for(;(step>=0 && i<=last)||(step<=0 && i>=last);i+=step){
        x=y+((i*85)+110);
        Place(gv_win,x);
    }
}
"""


def captured(code, field="gv_items[]"):
    tree = index(code)
    assert not tree["errors"], tree["errors"]
    facts = tree["widgets"]
    return any(facts["widgetOwners"][i][0]==field for i,*_ in facts["rawControls"])


assert captured(source)
dynamic = source.replace("items[2]", "items[slot]")
assert captured(dynamic)
assert not captured(dynamic.replace("last=4;", "slot=3;last=4;"))
assert captured(source.replace("x=y+", "slot=1;for(;slot<=last;slot+=step){x=y+").replace("win,x);", "win,x);}"))
for old,new in (
    ("last=4", "last=0"),
    ("last=4", "last=y"),
    ("last=4", "last=y+1"),
    ("step=1", "step=GetStep()"),
    ("x=y+", "break;x=y+"),
    ("x=y+", "Wait(1,c_timeGame);x=y+"),
    ("x=y+", "x=DialogControlLastCreated()+"),
    ("Place(gv_win,x)", "Place(gv_win,DialogControlLastCreated())"),
    ("Place(gv_win,x)", "Other(gv_win,x)"),
    ("DialogControlCreate(w,", "Use(DialogControlLastCreated());DialogControlCreate(w,"),
):
    assert not captured(source.replace(old,new)),new

member = source.replace("int[9] gv_items;", "struct Panel { int label; }; Panel gv_ui;").replace(
    "gv_items[2]", "gv_ui.label").replace("x=y+", "x=-90+y+")
assert captured(member, "gv_ui.label")
for change in ("last=0", "last=DialogControlLastCreated()"):
    assert not captured(member.replace("last=4", change), "gv_ui.label")
assert not captured(member.replace("-90", "-GetX()"), "gv_ui.label")
assert not captured(member.replace("gv_ui.label", "gv_ui[Pick()].label"), "gv_ui[].label")
