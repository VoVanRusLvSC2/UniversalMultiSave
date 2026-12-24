import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import verify_worker
root=ET.fromstring("<TriggerData/>")
def row(i):
    return f"""
    DialogCreate(200,100,c_anchorLeft,0,-50,true);
    gv_ui.lv_win[{i}]=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),170,70,c_anchorTopLeft,15,15,StringExternal("Param/Value/ABC"),ColorWithAlpha(0,0,0,0),false,2.0);
    gv_ui.lv_text[{i}]=DialogControlLastCreated();
"""
src="""struct Menu { int[4] lv_win; int[4] lv_text; };
Menu gv_ui;
void Build() {
"""+row(1)+row(3)+"""
}
void Drop(int i){DialogDestroy(gv_ui.lv_win[i]);}
"""
def prepare(s):
    return scan_scripts(root,"",{"menu":s})
state=prepare(src)
from ums_scenario.presentation import binding_key

code,report=generate("",[],[],expanded=True,scripts=state)
verify_worker(code)
assert report.count("ScalarWidgetFactory") == 4
assert code.count("if (i0!=1 && i0!=3)") == 4
for i in (1,3):
    window=f"gv_ui.lv_win[{i}]"
    child=f"gv_ui.lv_text[{i}]"
    owner=binding_key(window,"Dialog")
    key=binding_key(child,"Control")
    assert f'UMSL47_Claim("{owner}",false,UMSL47_DialogLastCreated())' in code
    assert f'UMSL47_Claim("{key}",true,UMSL47_DialogControlLastCreated())' in code
    assert f'UMSL47_ChildLive({child},{window})' in code
    assert f'UMSL47_ChildLive({child},gv_ui.lv_win[{4-i}])' not in code
for bad in (src.replace("lv_text[3]","lv_text[2]"),src.replace("lv_win[3]","lv_win[1]"),
            src.replace("[3]","[4]"),src.replace("lv_win[3]","lv_win[GetSlot()]"),
            src.replace("void Drop","void Replace(){gv_ui.lv_text[1]=Other();} void Drop")):
    assert not prepare(bad).scalar_widgets
print("PASS sparse indexed windows, child identity, dynamic and conflicting writers")
