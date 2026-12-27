"""Inactive GUI actions cannot publish an otherwise private callback."""
import xml.etree.ElementTree as ET
from ums_scenario.frontend.recovery_ast import permanent_triggers
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate

sample = """
int gv_widget;
trigger gt_show;
bool gt_show_Func(bool testConds,bool runActions){return true;}
void gt_show_Init(){gt_show=TriggerCreate("gt_show_Func");}
void InitTriggers(){gt_show_Init();}
void InitMap(){InitTriggers();}
void InitGlobals(){gv_widget=c_invalidDialogControlId;}
void gf_Create(int slot){
    libNtve_gf_DisplayScreenButton(slot,StringToText(""),25,25,c_anchorTop,4,0,gt_show);
    gv_widget=DialogControlLastCreated();
}
"""
def scan(source,files=None):
    return scan_scripts(ET.fromstring("<TriggerData/>"),source,files or {})

state = scan(sample)
code, report = generate(sample,[],[],expanded=True,scripts=state)

assert "Supported\ttrigger\tgt_show\tSingle startup binding gt_show_Func, no subscriptions" in report
assert "UMS_RegisterTrigger(k,gt_show)" in code
assert code.count('TriggerGetFunction(gt_show)!="gt_show_Func"') == 2
assert "libNtve_gf_DisplayScreenButton(" not in code
assert not permanent_triggers(sample)
assert permanent_triggers(sample,unused_actions=state.unused_actions)=={"gt_show":["gt_show_Func",[]]}
for use in ["gf_Create(1);","Other(gf_Create);",'Other("gf_Create");',
            "TriggerCreate(NextName());","TriggerDestroy(gt_show);","Other(gt_show);"]:
    changed=sample+"void User(){"+use+"}"
    # A stale caller analysis cannot override the final tree.
    assert not permanent_triggers(changed,unused_actions=state.unused_actions),use
for usage in ("gf_Create(1);","TriggerDestroy(gt_show);"):
    assert not scan(sample,{"Local.galaxy":"void External(){"+usage+"}"}).unused_actions
assert not scan(sample.replace("int slot","")).unused_actions
print("PASS unreachable screen publication, callback binding, include escapes and stale AST evidence")
