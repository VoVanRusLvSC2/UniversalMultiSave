"""Follow click selection through a resumable worker, including scope."""
from ums_scenario.verification.click_routes import describe, verify_click_routes
from ums_scenario.parser.lexer import tokens, pairs

loop = """i=0; for(;i<=last;i+=1){
    if(EventDialogControl()==gv_menu.box[i]){choice=i;}
}"""
source = """struct Menu { int[3] box; }; Menu gv_menu; trigger gt_click;
bool OnClick(bool conditions,bool actions){
    int choice; int i; const int last=1;
    if(conditions){if(!((EventDialogControl()==gv_menu.box[0])||
        (EventDialogControl()==gv_menu.box[1]))){return false;}}
    if(actions){""" + loop + """} return true;
}
void InitMap(){
    gt_click=TriggerCreate("OnClick");
    TriggerAddEventDialogControl(gt_click,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
}"""


def report(script):
    rows = ["LiveControl48\tControl\tgv_menu.box[i0]\tgv_window\tc_triggerControlTypeButton"]
    describe(script, {"gt_click":"OnClick"}, {"gv_menu.box[i0]"}, rows)
    return rows


rows = report(source)
assert len(rows)==4 and rows[-1].startswith("ClickSelection48"), rows
for variant in ("i+=2", "i+=choice"):
    assert len(report(source.replace("i+=1",variant)))==3
assert len(report(source.replace("box[1]", "box[2]")))==3


def verify(script):
    stream = list(tokens(script))
    assert verify_click_routes(stream, pairs(stream), rows)==2


worker = source.replace(loop, "UMSW_Run1();") + """
bool UMSW_Run1(){
    int choice; int i; const int last=1; int uwEventDialogControl;
    uwEventDialogControl=EventDialogControl();
""" + loop.replace("EventDialogControl()", "uwEventDialogControl") + "return true;}"
for script in (source,worker):
    verify(script)
    for old,new in (("choice=i;", ""), ("choice=i;", "other=i;"),
                    ("choice=i;}", "}choice=i;"), ("i+=1","i+=2"), ("i<=last","i<last"),
                    ("last=1","last=2"), ("box[i]", "box[0]")):
        try:
            verify(script.replace(old,new))
        except ValueError:
            continue
        raise AssertionError((old,new))
print("PASS click selection")
