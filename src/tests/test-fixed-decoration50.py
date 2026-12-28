"""An unclaimed startup caption uses the checked control and fixed-cell codecs."""
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
source="""trigger gt_Init;
int[3] gv_window;

void InitGlobals(){
 int init_i;
 for(init_i=0;init_i<3;init_i+=1){gv_window[init_i]=c_invalidDialogId;}
}
bool Boot(bool testIt,bool runIt){
    if (!runIt) {return true;}
    DialogCreate(480,240,c_anchorTop,30,40,false);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);
    DialogSetImageVisible(DialogLastCreated(),false);
    gv_window[1]=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),100,50,c_anchorTopLeft,50,50,StringExternal("Param/Value/Tip"),ColorWithAlpha(0,0,0,0),false,2.0);
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);
    return true;
}
void InitTrigger(){
 gt_Init=TriggerCreate("Boot");
 TriggerAddEventMapInit(gt_Init);
}
void InitMap(){InitGlobals();InitTrigger();}
void Show(){DialogSetVisible(gv_window[1],PlayerGroupAll(),true);}
"""
from ums_scenario.analysis.overwritten_controls import retain_controls
sc=retain_controls({},source)

assert sc != source and retain_controls({},sc) == sc
assert sc.index("DialogControlSetVisible") < sc.index("= DialogControlLastCreated()")
assert sc.count("libNtve_gf_CreateDialogItemLabel") == 1
code,report=generate(sc,(),(),expanded=True)
assert "Supported\tDialog\tgv_window[i0]\tFixed startup window." in report
assert "Supported\tControl\tgv_umsCaption" in report
assert "FixedCell49\tDialog\tgv_window[i0]\t1\t3" in report
assert "Partial\t" not in report
stream=list(tokens(code))
verify_live_owners(stream,pairs(stream),report.splitlines())
for old,new in (
    ("50,50,StringExternal", "50,GetOffset(),StringExternal"),
    ("PlayerGroupAll(),true);\n    return", "PlayerGroupSingle(2),true);\n    return"),
    ("DialogCreate(480", "Wait(1,c_timeGame); DialogCreate(480"),
    ("gv_window[1]=", "gv_window[Next()]="),
    ("    return true;", "    Consume(DialogControlLastCreated()); return true;"),
    ("TriggerAddEventMapInit(gt_Init);","TriggerAddEventMapInit(gt_Init);TriggerExecute(gt_Init,true,false);"),
):
    changed=source.replace(old,new)
    assert changed!=source and retain_controls({},changed)==changed, new
assert retain_controls({"foreign":"text StringExternal(string key);"},source)==source
print("PASS trailing localized caption, fixed-cell layout, no duplicate publication and unsafe arguments rejected")
