"""Only a single self-disabling first allocation may precede retained replacements."""
from ums_scenario.templates import galaxy
from ums_scenario.fields import generate
source=galaxy('RetainDialogControl')+"""
int gv_dialog;
int gv_name;
playergroup gv_team;
trigger gt_first;
trigger gt_next;
void Build(){
    DialogCreate(600,250,c_anchorLeft,0,-150,true);
    gv_dialog = DialogLastCreated();
    DialogSetTitle(gv_dialog,StringExternal("Hints"));
    DialogSetTransparency(gv_dialog,25.0);
    libNtve_gf_CreateDialogItemLabel(gv_dialog,300,30,c_anchorTop,0,0,StringExternal("Name"),Color(100,100,100),false,0.0);
}
bool First(bool check,bool run){
    if (!run) {return true;}
    if (run) {
        libNtve_gf_CreateDialogItemLabel(gv_dialog,500,250,c_anchorTopLeft,50,100,StringExternal("HintA"),ColorWithAlpha(0,0,0,0),false,2.0);
        gv_name=DialogControlLastCreated();
        DialogSetVisible(gv_dialog,gv_team,true);
        TriggerEnable(TriggerGetCurrent(),false);
        TriggerEnable(gt_next,true);
    }
    return true;
}
bool Next(bool check,bool run){
    if (!run) {return true;}
    if (run) {
        UMSL47_HideDialogControl(gv_name);
        libNtve_gf_CreateDialogItemLabel(gv_dialog,500,250,c_anchorTopLeft,50,100,StringExternal("HintB"),ColorWithAlpha(0,0,0,0),false,2.0);
        gv_name=DialogControlLastCreated();
        DialogSetVisible(gv_dialog,gv_team,true);
        TriggerEnable(TriggerGetCurrent(),false);
    }
    return true;
}
void First_Init(){
    gt_first=TriggerCreate("First");
    TriggerAddEventPlayerPropChange(gt_first,1,c_playerPropMinerals);
}
void Next_Init(){
    gt_next=TriggerCreate("Next");
    TriggerEnable(gt_next,false);
    TriggerAddEventPlayerPropChange(gt_next,1,c_playerPropMinerals);
}
void InitMap(){First_Init();Next_Init();}
"""

def report_for(script):
    return generate(script, (), (), expanded=True)[1]

accepted = report_for(source)
assert "RetainedLabel50\tControl\tgv_name\tgv_dialog\tFirst:gt_first\tNext:gt_next" in accepted
assert "SplitChild48\tControl\tgv_name\tgv_dialog" in accepted
assert "BuilderControl49\tControl\tgv_name\tgv_dialog\tc_triggerControlTypeLabel\tRaw48" in accepted
for change in (
    source.replace("TriggerEnable(gt_next,false);", ""),
    source.replace("gt_next,true);", "gt_next,true);TriggerEnable(TriggerGetCurrent(),true);"),
    source.replace("gt_next,true);", "gt_next,true);TriggerEnable(gt_next,true);"),
    source.replace("if (run)", "if (Unknown())"),
    source + "void Reenter(){TriggerEnable(gt_next,true);}",
    source.replace("UMSL47_HideDialogControl(gv_name);", ""),
    source.replace("TriggerGetCurrent(),false", "TriggerGetCurrent(),true"),
    source.replace("TriggerEnable(gt_next,true)", "TriggerEnable(gt_first,true)"),
    source.replace("gv_dialog,500", "gv_dialog,300",1),
    source.replace("UMSL47_HideDialogControl(gv_name);","UMSL47_HideDialogControl(gv_name);Wait(1,c_timeGame);"),
    source + "void Reenter(){TriggerExecute(gt_first,true,false);}",
    source + "void Leak(){Unknown(gv_name);}",
    source.replace("PlayerGroupAll(),false", "PlayerGroupAll(),true"),
):
    assert "RetainedLabel50" not in report_for(change), change
print("PASS self-disabled first publication, ordered replacements and negative controls")

from ums_scenario.verification.registered_controls import verify_sequences
accepted = accepted.splitlines()
verify_sequences(accepted)
for omitted in ("gt_next", "SplitChild48", "BuilderControl49"):
    rows = [r for r in accepted if r.startswith("RetainedLabel50") or omitted not in r]
    try:
        verify_sequences(rows)
    except ValueError:
        pass
    else:
        raise AssertionError(omitted)
