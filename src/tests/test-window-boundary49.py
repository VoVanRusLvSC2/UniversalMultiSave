"""Follow a control cursor past window setup only with a closed effect chain."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.registered_effects import isolated_effects


def effects(extra="", priority="-5", group="PlayerGroupAll()", destination="gv_next"):
    source = f"""
int gv_host;
int gv_label;
int gv_next;
struct Windows {{ int child; }};
Windows gv_windows;
void Init() {{
    DialogCreate(100,50,c_anchorCenter,0,0,false);
    gv_host=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(gv_host,80,40,c_anchorCenter,0,0,StringToText(""),Color(100,100,100),false,1.0);
    gv_label=DialogControlLastCreated();
    libNtve_gf_SetDialogItemRenderPriority(DialogControlLastCreated(),{priority},{group});
    DialogCreate(50,30,c_anchorTop,0,0,false);
    DialogSetImageVisible(DialogLastCreated(),false);
    {destination}=DialogLastCreated();
    {extra}
    DialogControlCreate(gv_next,c_triggerControlTypeButton);
}}
"""
    facts=index(source)["widgets"]
    return isolated_effects(facts,[]).get("gv_label")


assert effects() == ("c_triggerControlTypeLabel", ["libNtve_gf_SetDialogItemRenderPriority"],
                     ["libNtve_gf_SetDialogItemRenderPriority"]), effects()
for unsafe in ("gv_next=DialogControlLastCreated();", "Wait(0.1,0);", "Wait(0.1,c_timeGame);", "Other();",
               "DialogSetVisible(gv_next,PlayerGroupAll(),Uses(DialogControlLastCreated()));"):
    assert not effects(unsafe), unsafe
assert effects(destination="gv_windows.child")==effects()
assert not effects(destination="gv_windows[Next()].child")
assert not effects(priority="Other()")
assert not effects(group="PlayerGroupSingle(1)")
print("PASS window boundaries, signed priority, escaping cursor and seat guards")
