from ums_scenario.rewind import rewind_handlers
from ums_scenario.templates import Lifecycle

code = """
trigger gt_watch;
void Watch() {
    gt_watch=TriggerCreate("gt_watch_Func");
    TriggerAddEventUnitRange(gt_watch,null,UnitFromId(55),2.5,true);
    TriggerAddEventUnitSelected(gt_watch,UnitRefFromUnit(UnitFromId(42)),c_playerAny,true);
    TriggerAddEventUnitCargo(gt_watch,UnitRefFromUnit(UnitFromId(43)),false);
    TriggerAddEventUnitRange(gt_watch,null,UnitFromId(56),Radius(),true);
    TriggerAddEventUnitRange(gt_watch,GetFilter(),UnitFromId(57),2.5,true);
    TriggerAddEventUnitRange(gt_watch,null,UnitFromId(58),2.5,ShouldRun());
}
void InitMap(){Watch();}
"""
def replay(src):
    return rewind_handlers(src, "void Capture(){UMS_RegisterTrigger(k,gt_watch);}", Lifecycle())[0]
out=replay(code)
assert "TriggerAddEventUnitRange(gt_watch,null,u, 2.5, true)" in out, out
assert "TriggerAddEventUnitSelected(gt_watch,UnitRefFromUnit(u), c_playerAny, true)" in out
assert "TriggerAddEventUnitCargo(gt_watch,UnitRefFromUnit(u), false)" in out
assert out.count("TriggerAddEvent")==3
assert "Radius" not in out and "GetFilter" not in out and "ShouldRun" not in out
assert "TriggerAddEvent" not in replay(code.replace("Watch();", "if(b){Watch();}"))
assert "TriggerAddEventUnitSelected" not in replay("int c_playerAny;"+code)
assert "TriggerAddEventUnitRange" not in replay(code+"void TriggerAddEventUnitRange(){}")
print("PASS startup range centers and placed unit event signatures, excluding computed filters and shadows")

pair = """
trigger gt_A;
trigger gt_Z;
void Alpha(){TriggerAddEventUnitDied(gt_A,UnitRefFromUnit(UnitFromId(55)));}
void Last(){TriggerAddEventUnitDied(gt_Z,UnitRefFromUnit(UnitFromId(55)));}
void InitMap(){Last(); Alpha();}
"""
ordered,_ = rewind_handlers(pair,"void Save(){UMS_RegisterTrigger(k,gt_A);UMS_RegisterTrigger(j,gt_Z);}",Lifecycle())
assert ordered.index("TriggerAddEventUnitDied(gt_Z")<ordered.index("TriggerAddEventUnitDied(gt_A")
print("PASS replacement listeners preserve startup invocation order across functions")
