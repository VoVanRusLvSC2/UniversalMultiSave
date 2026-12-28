"""An editor-generated array of records can own one objective per cell."""
from ums_scenario.frontend.recovery_ast import objective_members, index
from ums_scenario.fields import generate

source = """
struct gs_Record {
    text lv_caption;
    int lv_goal;
};
const int gv_limit=2;
gs_Record[gv_limit+1] gv_rows;
trigger gt_setup;
trigger gt_start;
void InitGlobals(){
    int i;
    for(i=0;i<=gv_limit;i+=1){gv_rows[i].lv_goal=c_invalidObjectiveId;}
}
int Make(text title){
    ObjectiveCreate(title,StringToText(""),c_objectiveStateHidden,true);
    return ObjectiveLastCreated();
}
bool Setup(bool test,bool run){
    int i;
    if(!run){return true;}
    i=1;
    gv_rows[i].lv_caption=StringToText("first");
    gv_rows[i].lv_goal=Make(gv_rows[i].lv_caption);
    i=2;
    gv_rows[i].lv_goal=Make(gv_rows[i].lv_caption);
    return true;
}
bool Start(bool test,bool run){
    if(!run){return true;}
    TriggerExecute(gt_setup,true,true);
    return true;
}
void InitTriggers(){
    gt_setup=TriggerCreate("Setup");
    gt_start=TriggerCreate("Start");
    TriggerAddEventMapInit(gt_start);
}
void InitMap(){InitGlobals(); InitTriggers();}
void Update(){ObjectiveSetState(gv_rows[1].lv_goal,c_objectiveStateCompleted);}
"""
proof = [["gv_rows[].lv_goal", [1,2], ["Make"], ["Setup","Start"]]]
assert objective_members(source)==proof
for hidden in ["gt_setup","gv_rows","Start","Make","ObjectiveCreate","TriggerExecute"]:
    assert not objective_members(source,{hidden}), hidden
for edit in [
    ("i=2;", "i=1;"), ("i=2;", "i=3;"), ("i=2;", "i=Pick();"),
    ("i=2;", "i=2; i+=1;"),
    ("InitGlobals();", "InitGlobals(); InitGlobals();"),
    ("InitTriggers();", "if(true){InitTriggers();}"),
    ("TriggerExecute(gt_setup,true,true);", "TriggerExecute(gt_setup,true,true); TriggerExecute(gt_setup,true,true);"),
    ("return ObjectiveLastCreated();", "Wait(1,c_timeGame);return ObjectiveLastCreated();"),
    ("void Update(){", "void Update(){int extra=gv_rows[1].lv_goal;"),
    ("void Update(){", "void Update(){gv_rows[1]=gv_rows[2];"),
    ("void Update(){", "void Update(){ObjectiveDestroy(gv_rows[1].lv_goal);"),
    ("void Update(){", "void Update(){Other(gv_rows[1]);"),
    ("void Update(){", "void Update(){TriggerExecute(gt_start,true,false);"),
    ("void Update(){", "void Update(){Other(ObjectiveLastCreated());"),
    ("void Update(){", "void Update(){TriggerCreate(Callback());"),
    ("void Update(){", "void Update(){gv_rows[1].lv_goal=c_invalidObjectiveId;"),
]:
    assert not objective_members(source.replace(*edit)),edit

code,report=generate(source,(),(),expanded=True)
assert "ObjectiveMember50\tObjective\tgv_rows[i0].lv_goal\t1,2\tMake\tSetup,Start" in report, report[:600]
assert code.count("UMSX_Objective(gv_rows[")==2
assert code.count("UMSF50_CheckObjective(k,gv_rows[")==1
assert not index(code)["errors"], index(code)["errors"][:2]
from ums_scenario.verification.objective_members import verify
from ums_scenario.parser.lexer import tokens

verify(tokens(code), report.splitlines())
for remove in ("UMSF50_CheckObjective(k,gv_rows[i0].lv_goal);", "UMSX_Objective(gv_rows[i0].lv_goal,k,true)", "ObjectiveVisible(id,target)"):
    try:
        verify(tokens(code.replace(remove, "")), report.splitlines())
    except ValueError:
        continue
    raise AssertionError(remove)
unsafe=source.replace("i=2;", "i=1;")
code,report=generate(unsafe,(),(),expanded=True)
assert "UMSF50_CheckObjective" not in code and "Live objective text" in report
print("PASS record ownership, single startup chain, bounded slots and live fallback")

# A record's objective constructors must never replace the independent
# trigger factory table, irrespective of the declaration order.
private = """
bool gt_Private_Func(bool testConds,bool runActions) {return true;}
void gt_Private_Init() {gt_Private=TriggerCreate("gt_Private_Func");}
void Retire() {TriggerDestroy(gt_Private);}
"""
for before in (False, True):
    pos = "const int gv_limit" if before else "trigger gt_start;"
    combined = source.replace(pos, "trigger gt_Private;\n"+pos).replace(
        "void InitMap(){", private+"void InitMap(){gt_Private_Init();")
    code, report = generate(combined, (), (), expanded=True)
    assert "ObjectiveMember50\tObjective" in report
    assert "TriggerFactory\ttrigger\tgt_Private\t" in report
    assert 'UMSX_OwnTrigger(k,gt_Private,"gt_Private_Func")' in code
