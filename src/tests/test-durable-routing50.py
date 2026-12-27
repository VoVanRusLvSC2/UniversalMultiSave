"""Adding unrelated retirement must preserve a complete owner and event graph."""
from xml.etree import ElementTree

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import pairs, tokens
from ums_scenario.verification.click_routes import verify_click_routes
from ums_scenario.verification.live_owners import verify_live_owners


SOURCE = """
int[5] gv_window;
int[5][4] gv_close;
int[5] gv_menu;
trigger gt_pick;
void Menu(int i){
    DialogCreate(77,100,c_anchorTop,0,0,false);
    gv_window[i]=DialogLastCreated();
    DialogControlCreate(gv_window[i],c_triggerControlTypeButton);
    gv_close[i][0]=DialogControlLastCreated();
    DialogControlSetEnabled(gv_close[i][0],PlayerGroupAll(),false);
    DialogControlCreate(gv_window[i],c_triggerControlTypeButton);
    gv_menu[i]=DialogControlLastCreated();
}
bool Pick(bool conditions,bool actions){
    if(EventDialogControl()==gv_close[EventPlayer()][0]){return true;}
    if(EventDialogControl()==gv_menu[EventPlayer()]){return true;}
    return false;
}
void InitMap(){
    gt_pick=TriggerCreate("Pick");
    TriggerAddEventDialogControl(gt_pick,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
}
"""
OTHER = "int gv_spare; void Release(){DialogDestroy(gv_spare);}"


def build(src):
    state = scan_scripts(ElementTree.Element("TriggerData"), src, {})
    adapter, report = generate(src, [], [], expanded=True, scripts=state)
    return state, adapter + src, report.splitlines()


def check(code, rows):
    stream = list(tokens(code))
    ends = pairs(stream)
    verify_live_owners(stream, ends, rows)
    verify_click_routes(stream, ends, rows)


def evidence(rows):
    return [r for r in rows if r.startswith(("GraphControl49", "WindowEdge49", "IndexedClick49"))]


_, base, original = build(SOURCE)
state, code, report = build(SOURCE + OTHER)
assert state.widgets["gv_close[][]"] == state.widgets["gv_menu[]"] == "Control"
assert len(evidence(original)) == 6 and evidence(original) == evidence(report)
check(base, original)
check(code, report)
for old, new in (("gv_close[EventPlayer()][0]", "gv_close[EventPlayer()][1]"),
                 ("UMSF49_GraphControl(k,gv_menu", "Missing(k,gv_menu")):
    assert old in code
    try:
        check(code.replace(old, new), report)
    except ValueError:
        continue
    raise AssertionError(old)

for unsafe in ("Opaque(gv_close[i][0]);", "DialogControlDestroy(gv_close[i][0]);"):
    bad = SOURCE.replace("gv_menu[i]=DialogControlLastCreated();", "gv_menu[i]=DialogControlLastCreated();" + unsafe)
    _, _, rows = build(bad + OTHER)
    assert not any(r.startswith("GraphControl49\tControl\tgv_close") for r in rows)

print("PASS lifetime analysis keeps independent owner edges and click checks, rejects escaping and retired controls")
