from ums_scenario.frontend.recovery_ast import owned_objectives
from ums_scenario.fields import generate

source="""int[12] gv_tasks;
void Set(int p,text name) {
    if (gv_tasks[p-1]==0) {
        gv_tasks[p-1]=ObjectiveCreateForPlayers(name,StringToText(""),c_objectiveStateActive,true,PlayerGroupSingle(p));
    }
    ObjectiveSetName(gv_tasks[p-1],name);
    ObjectiveSetState(gv_tasks[p-1],c_objectiveStateActive);
}
"""
assert owned_objectives(source)=={"gv_tasks[]"}
for use in ["Other(gv_tasks[0]);","gv_tasks[0]=7;","alias=gv_tasks[2];",
            "ObjectiveDestroy(gv_tasks[1]);","alias=ObjectiveLastCreated();"]:
    assert not owned_objectives(source+"void Alter(){"+use+"}")
code,report=generate(source,(),(),expanded=True)
assert not owned_objectives(source.replace("==0","!=0"))
assert not owned_objectives(source.replace("p-1","Pick()"))
assert not owned_objectives(source.replace("gv_tasks[p-1]==0","gv_tasks[0]==0"))
assert code.count("UMSX_Objective(gv_tasks[")==2
print("PASS direct per-player objective arrays retain text, audience and lifetime without claiming aliases")

borrowed=source.replace("==0","!=0")
code,report=generate(borrowed,(),(),expanded=True)
assert "Live objective text" in report and "UMSX_Objective(" not in code
assert code.count("libA55E0401_gf_GuiGoalIO(")==2
assert "ObjectiveSetState(gv_tasks[" in code and "UMS_LoadInt(k)-1" in code
print("PASS shared objective uses the non-owning serializer and retains the legacy state reader")
