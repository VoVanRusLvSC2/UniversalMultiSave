"""Preserve static setup when a final player loop only updates journaled properties."""
from ums_scenario.compiler.dialogs import project_families
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index


source = """
int gv_panel;
int gv_meter;
int gv_label;
int[17] gv_score;

void Refresh(int seat){
    fixed amount;
    if(PlayerStatus(seat)==c_playerStatusActive){
        amount=gv_score[seat]*1.0;
        libNtve_gf_SetDialogItemCurrentValue(gv_meter,amount,PlayerGroupSingle(seat));
        libNtve_gf_SetDialogItemTooltip(gv_meter,StringExternal("Info"),PlayerGroupSingle(seat));
        libNtve_gf_SetDialogItemText(gv_label,IntToText(gv_score[seat]),PlayerGroupSingle(seat));
    }
}

bool Build(bool check,bool run){
    int i;
    DialogCreate(200,100,c_anchorCenter,0,0,true);
    gv_panel=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeProgressBar);
    libNtve_gf_SetDialogItemTintColor(DialogControlLastCreated(),Color(20*100/255,50,0),PlayerGroupAll());
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),170,40);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,20,20);
    libNtve_gf_SetDialogItemMinimumValue(DialogControlLastCreated(),0.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemMaximumValue(DialogControlLastCreated(),100.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemCurrentValue(DialogControlLastCreated(),0.0,PlayerGroupAll());
    gv_meter=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),200,50,c_anchorTop,0,0,StringExternal("Caption"),ColorWithAlpha(0,0,0,0),false,2.0);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Title",PlayerGroupAll());
    libNtve_gf_SetDialogItemRenderPriority(DialogControlLastCreated(),520,PlayerGroupAll());
    gv_label=DialogControlLastCreated();
    i=1;
    for(;i<=15;i+=1){
        Refresh(i);
    }
    return true;
}
"""

dialogs,children,_=project_families(source)
body=dialogs["gv_panel"]
assert body.index("TintColor")<body.index("gv_meter")<body.index("RenderPriority")<body.index("gv_label")
assert "Refresh(" not in body and "gv_score" not in body
assert set(children)=={"gv_meter","gv_label"}
for child,setting in (("gv_meter","TintColor"),("gv_label","RenderPriority")):
    assert setting in children[child][1]
code,report=generate(source,(),(),expanded=True)
assert "Refresh(i)" not in code and not index(code)["errors"]
assert "TintColor(" in code and "RenderPriority(" in code
print("PASS static meter and caption recreated without rerunning the player update")

for before,after in (
    ("amount=gv_score[seat]*1.0;", "gv_score[seat]=10;"),
    ("amount=gv_score[seat]*1.0;", "gv_score[seat]+=1;"),
    ("amount=gv_score[seat]*1.0;", "Unknown();"),
    ("IntToText(gv_score[seat])","IntToText(DialogControlLastCreated())"),
    ("PlayerGroupSingle(seat)", "PlayerGroupSingle(2)"),
    ("Refresh(i);", "Refresh(i); DialogControlDestroy(gv_label);"),
    ("Refresh(i);", "Refresh(Unknown());"),
    ("i+=1","gv_label+=1"),
    ("i<=15","i<=Unknown()"),
):
    assert before in source
    _,children,_=project_families(source.replace(before,after))
    assert "gv_label" not in children,before
assert "gv_label" not in project_families(source,include_names=["Refresh"])[1]
print("PASS foreign calls, state writes, cursor reads and mismatched seats remain unproven")
