from ums_scenario.analysis.actor_owners import observe_map_actors
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate

source="""// Global Variables
void Create() {
    libNtve_gf_CreateModelAtPoint("Orb",p);
    ActorSend(libNtve_gf_ActorLastCreated(),"SetScale 2");
    DataTableSetActor(true,key,libNtve_gf_ActorLastCreated());
}"""
def instrument(text):
    return observe_map_actors({},text,"",text,ScriptState())[0]
mapped=instrument(source)
assert "UMSV47_DataTableSetActor(true,key" in mapped
assert "UMSV47_libNtve_gf_CreateModelAtPoint(" in mapped
adapter,report=generate(source,(),(),expanded=True,transformed=mapped)
assert "ActorTable" in report
for phase in ["true","false"]:
    assert adapter.index("UMSV47_Begin("+phase+");") < adapter.index("UMSV47_TableIO("+phase+");")
for bad in [source.replace("true,key","false,key"),source.replace("ActorSend(","Other(); ActorSend("),
            source.replace("true,key,libNtve_gf_ActorLastCreated()","true,key,foreign")]:
    assert instrument(bad)==bad
print("PASS shared actor constructor provenance, opaque call, local key and save/load routing")

color=source.replace('"SetScale 2"','libNtve_gf_SetTintColor(Color(1,2,3))')
assert "UMSV47_DataTableSetActor(true,key" in instrument(color)

shadow=color+"\ncolor Color(int a,int b,int c){return null;}"
assert instrument(shadow)==shadow

speed=source.replace('"SetScale 2"','libNtve_gf_AnimSetTimeScaleGlobal(1.0)')
assert "UMSV47_DataTableSetActor(true,key" in instrument(speed)
for bad in (speed+"\nstring libNtve_gf_AnimSetTimeScaleGlobal(fixed f){return null;}",
            speed.replace("(1.0)","(ChangeLastActor())")):
    assert instrument(bad)==bad
print("PASS global animation speed preserves actor provenance unless overridden or opaque")
