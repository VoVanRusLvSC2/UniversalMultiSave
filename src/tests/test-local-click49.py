"""A local event cursor can select multiple player buttons without escaping."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.click_routes import describe, verify_click_routes

source = """
int[4] gv_a;
int[4] gv_b;
trigger gt;
void Build(int i){
    DialogCreate(100,100,c_anchorTop,0,0,false);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    gv_a[i]=DialogControlLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    gv_b[i]=DialogControlLastCreated();
}
bool Pick(bool conditions,bool actions){
    int cursor;
    cursor=EventDialogControl();
    if(cursor==gv_a[EventPlayer()]){return true;}
    else if(cursor==gv_b[EventPlayer()]){return false;}
    return true;
}
void InitMap(){
    gt=TriggerCreate("Pick");
    TriggerAddEventDialogControl(gt,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
}
"""
paths = {"gv_a[i0]", "gv_b[i0]"}
rows = ["LiveControl48\tControl\t"+p for p in paths]
describe(source, {"gt":"Pick"}, paths, rows, paths)
assert sum(r.startswith("LocalClick49") for r in rows)==2, (rows,index(source)["widgets"]["localClicks"],index(source)["widgets"]["clicks"])


def check(text):
    stream = list(tokens(text))
    assert verify_click_routes(stream, pairs(stream), rows)==2


check(source)
for old,new in (("else if","if"), ("gv_b[EventPlayer()]","gv_b[1]"),
                ("EventDialogControl();","EventDialogControl(); Wait(1,0);"),
                ("c_playerAny","1"), ("int cursor;", "")):
    try:
        check(source.replace(old,new))
    except ValueError:
        continue
    raise AssertionError(old)
assert not index(source.replace("if(cursor==gv_a", "Wait(1,0); if(cursor==gv_a"))["widgets"]["localClicks"]
print("local click routes passed")
