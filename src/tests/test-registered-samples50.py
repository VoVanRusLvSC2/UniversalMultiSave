"""Check typed inherited colors through capture, preflight and remapped readback."""
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification import decorations, registered_controls

source = """
struct Hud { int lv_box; int lv_value; };
Hud gv_hud;
void Attach() {
    DialogCreate(65,30,c_anchorCenter,0,0,true);
    gv_hud.lv_box=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(gv_hud.lv_box,30,15,c_anchorCenter,0,0,StringToText(""),ColorWithAlpha(0,0,0,0),false,1.0);
    gv_hud.lv_value=DialogControlLastCreated();
}
void Change() {
    libNtve_gf_SetDialogItemColor(gv_hud.lv_value,Color(10,20,30),PlayerGroupSingle(2));
}
void Drop() { DialogDestroy(gv_hud.lv_box); }
"""


def build(program):
    state = scan_scripts(ET.fromstring("<TriggerData/>"), "", {"hud": program})
    return generate("", [], [], expanded=True, scripts=state)[:2]


code, report = build(source)


def verify(script, evidence):
    stream = list(tokens(script))
    ends = pairs(stream)
    rows = evidence.splitlines()
    registered_controls.verify(stream, ends, rows)
    decorations.verify([t.text for t in stream], ends, rows, {}, {})


assert "RegisteredSample50\tControl\tgv_hud.lv_value\tLabel\t1" in report
verify(code, report)
try:
    verify(code, report.replace("RegisteredSample50", "MissingSample"))
except ValueError:
    pass
else:
    raise AssertionError("Undeclared sample was accepted")
for needle in ("UMSF49_SampleLive(k,", "UMSF49_SampleRecord(k,0,",
               "UMSF49_SampleRecord(k,gv_hud.lv_value,", 'k+"Raw48")==1 || !UMSF49_SampleRecord'):
    assert needle in code
    try:
        verify(code.replace(needle, "changed" + needle), report)
    except ValueError:
        continue
    raise AssertionError(needle)

image = (source.replace("ItemLabel", "ItemImage")
         .replace("ColorWithAlpha(0,0,0,0),false,1.0",
                  '"file.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal')
         .replace("ItemColor", "ItemDesaturationColor"))
code, report = build(image)
assert "RegisteredSample50\tControl\tgv_hud.lv_value\tImage\t32768" in report
verify(code, report)
for program in (source + "void Leak(){Escape(gv_hud.lv_value);}",
                source.replace("ItemColor", "ItemStyle"),
                image.replace("ItemDesaturationColor", "ItemUnknown")):
    assert "RegisteredSample50" not in build(program)[1]
