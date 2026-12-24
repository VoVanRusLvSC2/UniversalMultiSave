"""Only attribute an event-context warning to a startup call with AST evidence."""
from ums_scenario.compiler.regions import startup_event_diagnostics
from ums_scenario.frontend.recovery_ast import index


def report(s):
    return startup_event_diagnostics("map.galaxy",s,index(s))


source="""
void Register() {
    TriggerAddEventUnitRegion(gt_task, UnitRefFromUnit(
        EventUnit()), RegionFromId(13), true);
}
void InitTriggers(){Register();}
void InitMap(){InitTriggers();}
"""
row=report(source)
assert "line 4" in row and "Register calls TriggerAddEventUnitRegion with EventUnit()" in row,row
assert not report(source.replace("InitMap","OnClick"))
assert not report(source.replace("EventUnit()","UnitFromId(12)"))
assert not report(source+"unit EventUnit(){return null;}")
assert not report(source.replace("EventUnit()","null /* EventUnit() */"))
assert not report(source.replace("EventUnit()","null").replace("Register();","Register();EventUnit();"))
assert not report(source.replace("Register();","Register();Register();"))
print("PASS startup event-context diagnostics distinguish native getters, shadowing, ordinary handlers and comments")
