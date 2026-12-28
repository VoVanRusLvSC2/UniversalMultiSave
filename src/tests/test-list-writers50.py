"""An empty list can be populated later without replaying its dispatcher."""
from collections import Counter
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import observe_actions
from ums_scenario.verification.registered_controls import verify
import xml.etree.ElementTree as ET
source="""
string[16] gv_names;
text Choose(string name) {
    text label;
    if(name=="one") {label=StringExternal("Names/One");}
    else {label=StringExternal("Names/Other");}
    return label;
}
int gv_window;
int gv_menu;
void Open() {
    DialogCreate(500,500,c_anchorCenter,0,0,false);
    gv_window=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeListBox);
    gv_menu=DialogControlLastCreated();
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,36);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),240,330);
    return;
}
void OnClick() {
    DialogControlRemoveAllItems(gv_menu,PlayerGroupSingle(EventPlayer()));
    DialogControlAddItem(gv_menu,PlayerGroupSingle(EventPlayer()),StringExternal("Names/One"));
    DialogControlAddItem(gv_menu,PlayerGroupAll(),Choose(gv_names[EventPlayer()]));
}
"""

def check(packed, rows):
    stream = list(tokens(packed))
    verify(stream, pairs(stream), rows)


def rejected(packed, rows):
    try:
        check(packed, rows)
    except ValueError:
        return
    raise AssertionError("Changed list accepted")


for kind in ("ListBox", "Pulldown"):
    for private in (False, True):
        sample = source.replace("ListBox", kind)
        files = {"ui":sample+"void Close(){DialogDestroy(gv_window);}"} if private else {}
        base = "" if private else sample
        state = scan_scripts(ET.fromstring("<TriggerData/>"), base, files)
        code, report = generate(base, [], [], expanded=True, scripts=state)
        assert "Supported\tControl\tgv_menu\t" in report
        assert "Choose(" not in code
        packed = observe_actions(files.get("ui",base), {}, Counter(), {})+"\n"+code
        rows = report.splitlines()
        check(packed, rows)
        if not private:
            # Final assembly wraps the family constructor too. Matching replay
            # code cannot serve as evidence of a missing map-side writer.
            final = observe_actions(base, {}, Counter(), {})+"\n"+observe_actions(code, {}, Counter(), {})
            check(final, rows)
            marker = "UMSX_DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),240,330)"
            assert final.count(marker)==2
            rejected(final.replace(marker, "Discard()", 1), rows)
            last = final.rindex(marker)
            rejected(final[:last]+final[last:].replace(marker,"Discard()",1), rows)
        proof = next(row for row in rows if row.startswith("ListWriters50\t"))
        rejected(packed, rows+[proof])
        rejected(packed, [row for row in rows if row!=proof])
        for before, after in (("Choose(gv_names", "Other(gv_names"),
                              ("gv_names[EventPlayer()]", "gv_names[2]"),
                              ("UMSX_RemoveAllItems(gv_menu", "DialogControlRemoveAllItems(gv_menu"),
                              ("UMSX_AddItem(gv_menu", "UMSX_AddItem(gv_other"),
                              ("PlayerGroupSingle(EventPlayer())", "PlayerGroupAll()")):
            assert before in packed
            rejected(packed.replace(before, after), rows)
        rejected(packed+"void More(){UMSX_RemoveAllItems(gv_menu,PlayerGroupAll());}", rows)

for changed in (source.replace("text label;", "text label; Wait(1.0, c_timeGame);"),
                source.replace("text label;", "text label; gv_menu=0;"),
                source.replace("Choose(gv_names", "Other(gv_names"),
                source.replace("PlayerGroupSingle(EventPlayer())", "Audience()"),
                source+"void Leak(){Pass(gv_menu);}"):
    assert not index(changed)["widgets"]["registeredLists"]

print("PASS delayed per-seat list inserts, clear, text lookup, replay and corruption checks")
