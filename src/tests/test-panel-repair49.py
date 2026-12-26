import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index, verify_worker

source="""int[8] gv_hosts;
int[8] gv_icons;
int gv_window;
void Show(int i){
    DialogCreate(Width(),80,0,0,0,false);
    gv_window=DialogLastCreated();
    DialogControlCreate(gv_window,c_triggerControlTypePanel);
    gv_hosts[i]=DialogControlLastCreated();
    DialogControlCreateInPanelFromTemplate(gv_hosts[i],c_triggerControlTypeImage,"TriggerDialogFrame/TriggerControlImageTemplate");
    gv_icons[i]=DialogControlLastCreated();
}
void Drop(){DialogDestroy(gv_window);}
"""

def compile_ui(text):
    files={"ui":text}
    state=scan_scripts(ET.Element("TriggerData"), "", files)
    code,report=generate("",[],[],expanded=True,scripts=state)
    return state,code,report

state,code,report=compile_ui(source)

from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.verification.panel_repair import verify_panels


def verify(text,rows):
    stream=list(tokens(text))
    return verify_panels(stream,pairs(stream),rows.splitlines())


verify_worker(code)
assert verify(code,report)==1
assert "Template child repair under a surviving panel" in report
for changed in (code.replace("gv_hosts[i0],c_trigger","gv_hosts[1],c_trigger",1),
                code.replace("gv_icons[i0]=UMSP49_Transfer","other=UMSP49_Transfer"),
                code.replace("UMSL47_PanelLive(id) &&",""),
                code.replace("TriggerControlImageTemplate","UnprovenTemplate",1)):
    try:
        verify(changed,report)
    except ValueError:
        continue
    raise AssertionError("altered repair accepted")
for expr in ("gv_hosts[i+1]","gv_hosts[1]","GetPanel()"):
    state,_,_=compile_ui(source.replace("Template(gv_hosts[i]", "Template("+expr))
    assert not state.panel_templates
for unsafe in (source.replace("TriggerControlImageTemplate","Other"),
               source.replace("int[8] gv_hosts","int[3] gv_hosts"),
               source.replace("gv_icons[i]=Dialog", "gv_icons[i]=Other();gv_icons[i]=Dialog")):
    _,_,rows=compile_ui(unsafe)
    assert "PanelRepair49" not in rows
_,code,report=compile_ui(source.replace("Template(gv_hosts[i]", "Template(DialogControlLastCreated()"))
assert verify(code,report)==1
print("PASS panel repair requires matched cell, layout, parent claim and both transfer phases")
