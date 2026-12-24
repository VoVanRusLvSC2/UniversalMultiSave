"""Unconstructed map widgets must round trip as integer cells without a UI lookup."""
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate

sample="""int[13] gv_slots;
void Init(int i){gv_slots[i]=c_invalidDialogId;}
"""
def scan(extra="",files=None):
    return scan_scripts(ET.fromstring("<TriggerData/>"),sample+extra,files or {})

state=scan()
assert state.vacant_widgets=={"gv_slots[]":"Dialog"},state.vacant_widgets
for use in ["Other(gv_slots);","Other(gv_slots[2]);","gv_slots[i]=DialogLastCreated();",
            "gv_slots[1]=100;","int gv_slots;"]:
    assert not scan("void Change(int i){"+use+"}").vacant_widgets,use
assert not scan(files={"custom":"void Change(){Use(gv_slots[1]);}"}).vacant_widgets
print("PASS map widget arrays without destruction retain raw values only when no writes or escapes exist")
code,report=generate(sample,[],[],expanded=True,scripts=state)
assert "Supported\tDialog\tgv_slots[i0]\tAST default only" in report
assert "UMS_SaveInt(k,gv_slots[i0]);" in code
assert "gv_slots[i0]=UMS_LoadInt(k);" in code
assert all("Dialog" not in line for line in code.splitlines() if "gv_slots" in line)
print("PASS generated save and load use integer slots without calling Galaxy on invalid dialog IDs")
