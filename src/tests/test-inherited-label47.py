from pathlib import Path
import sys
from xml.etree import ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_inherited_label import exercise
from check_scalar_widgets import verify_inherited_labels


def probe(source):
    return scan_scripts(ET.fromstring("<TriggerData/>"),"",{"source":source})


source="""
struct Clock { int panel; int label; };
Clock gv_clock;
void Show(int secs) {
    DialogCreate(70,50,c_anchorTop,0,0,true);
    gv_clock.panel=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),60,40,c_anchorTop,0,0,TextTimeFormat(StringToText("<sec2/>"),secs),ColorWithAlpha(0,0,0,0),false,2.0);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Bold",PlayerGroupAll());
    gv_clock.label=DialogControlLastCreated();
    GrantReward();
}
void Close(){ DialogDestroy(gv_clock.panel); }
"""
style='    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Bold",PlayerGroupAll());'
for mutation in (
    source.replace("GrantReward();", "Use(gv_clock.label);"),
    source.replace("GrantReward();", "Use(gv_clock);"),
    source.replace("GrantReward();", "DialogControlCreate(gv_clock.panel, c_triggerControlTypeLabel);"),
    source.replace("GrantReward();", "DialogControlCreate(DialogLastCreated(), c_triggerControlTypeLabel);"),
    source.replace("GrantReward();", "DialogControlSetPositionRelative(gv_clock.label,PlayerGroupAll(),1,2,3,4,5);"),
    source.replace("0,0,0,0","0,0,0,255"),
    source.replace(style, "    Wait(1.0, c_timeGame);"+style),
):
    assert not probe(mutation).inherited_labels
print("PASS label reset excludes aliases, sibling creation, relative anchors, explicit tint and waits")

for sample in (source,source.replace(style,"")):
    state=probe(sample)
    assert state.inherited_labels=={"gv_clock.label":"gv_clock.panel"}
    code,report=generate("",[],[],expanded=True,scripts=state)
    assert not index(code)["errors"]
    rows=report.splitlines()
    assert exercise(code,next(r for r in rows if r.startswith("InheritedLabel\t")))==100
    stream=list(tokens(code))
    assert verify_inherited_labels(stream,pairs(stream),rows)==1
    key=binding_key("gv_clock.label","Control")
    for broken in (code.replace('UMSL47_LabelRecord("'+key,'UMSL47_LabelRecord("wrong'),
                   code.replace('UMSL47_LabelApplied(k,gv_clock.label);',''),
                   code.replace("UMSL47_LabelReset(k,gv_clock.label)","true")):
        stream=list(tokens(broken))
        try:
            verify_inherited_labels(stream,pairs(stream),rows)
        except ValueError:
            continue
        raise AssertionError("Invalid compiled label accepted")
print("PASS inherited tint rollback x100, mapped seats, no unnecessary rebuild, fresh session and damaged payloads")

source=source.replace('TextTimeFormat(StringToText("<sec2/>"),secs)','StringToText("First")')
body=source[source.index('    DialogCreate'):source.index('    GrantReward')]
both=source.replace("Clock gv_clock;", "Clock gv_clock; Clock gv_second;").replace("    GrantReward();",body.replace("gv_clock","gv_second"))
direct=both.replace("Label(DialogLastCreated(),","Label(gv_clock.panel,",1)
for case in (both,direct):
    state=probe(case)
    assert state.inherited_labels=={"gv_clock.label":"gv_clock.panel","gv_second.label":"gv_second.panel"}
    code,report=generate("",[],[],expanded=True,scripts=state)
    stream=list(tokens(code))
    assert verify_inherited_labels(stream,pairs(stream),report.splitlines())==2

for tail in ("Use(DialogControlLastCreated());", "if(true){DialogControlCreate(DialogLastCreated(),1);} Use(DialogControlLastCreated());"):
    bad=both.replace("gv_second.panel=DialogLastCreated();","gv_second.panel=DialogLastCreated();"+tail)
    assert "gv_clock.label" not in probe(bad).inherited_labels
bad=both.replace("gv_second.panel=DialogLastCreated();","gv_second.panel=DialogLastCreated();DialogControlCreate(gv_clock.panel,1);")
assert "gv_clock.label" not in probe(bad).inherited_labels
print("PASS consecutive windows retain separate last-dialog and last-control lifetimes")
