"""An indexed image family must retain the cursor proof for the dispatch site."""
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners

source = """
int gv_panel;
int[4] gv_layers;
trigger gt_show;
void InitGlobals(){
    int init_i;
    gv_panel=c_invalidDialogId;
    for(init_i=0;init_i<4;init_i+=1){gv_layers[init_i]=c_invalidDialogControlId;}
}
void InitMap(){gt_show=TriggerCreate("Show");}
bool Show(bool testConds,bool runActions){
    if (!runActions){return true;}
    libNtve_gf_CreateDialogItemImage(gv_panel,20,20,c_anchorTop,0,0,StringToText(""),"spark",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    return true;
}
void Build(){
    DialogCreate(100,100,c_anchorCenter,0,0,true);
    gv_panel=DialogLastCreated();
    DialogSetVisible(gv_panel,PlayerGroupAll(),true);
""" + "".join("""
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),60,60,c_anchorTop,0,0,StringToText(""),"layer",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_layers[%d]=DialogControlLastCreated();
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,100.0);
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.3,25.0);
""" % n for n in (1,2,3)) + """
    TriggerExecute(gt_show,true,false);
    Wait(0.5,c_timeGame);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),20,20,c_anchorTop,0,0,StringToText(""),"late",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
}
"""
def check(text,report):
    stream=list(tokens(text))
    verify_live_owners(stream,pairs(stream),report.splitlines())

claim="Supported\tControl\tgv_layers[i0]\t"
slots="ProjectedSlots49\tControl\tgv_layers[i0]\tgv_panel\t1,2,3"
code, report=generate(source,[],[],expanded=True)
assert slots in report and claim in report, report[:500]
check(code,report)
try:
    check(code,report.replace(slots,slots[:-1]+"2"))
except ValueError:
    pass
else:
    raise AssertionError("A duplicate projected slot was accepted")
facts=index(source)["widgets"]
assert any(row[2]==["3"] and set(deps)=={"gt_show","Show"} for row,deps in facts["flowControls"])
for bad in [
    source.replace("gv_layers[3]=", "gv_layers[2]="),
    source.replace("gv_layers[3]=", "gv_layers[index]="),
    source.replace("if (!runActions)", "Escape(DialogControlLastCreated()); if (!runActions)"),
    source.replace("TriggerExecute(gt_show,true,false);","TriggerExecute(gt_show,true,false);Escape(DialogControlLastCreated());"),
]:
    assert claim not in generate(bad,[],[],expanded=True)[1],bad
print("PASS indexed image writers require unique slots and a closed dispatch cursor")
