"""Read-only Recovery analyses may share one exact source, never stale facts."""
import json
from ums_scenario.frontend.recovery_ast import _vm

vm=_vm()
check=vm.eval("""(text)=>{
    const a=umsAnalysisFile("one",text);
    if(a!==umsAnalysisFile("two",text)) return false;
    umsAnalysisFile("fragment","void Test(){}");
    if(a!==umsAnalysisFile("again",text)) return false;
    const b=umsAnalysisFile("two",text.replace("Ping1","Ping2"));
    if(a===b) return false;
    if(umsAnalysisFile("one",text)===a) return false;
    umsAnalysisFile("broken",text+"}");
    if(umsQueryTree!==null || umsQuerySource!==null) return false;
    umsAnalysisFile("small","int x;");
    return umsQueryTree===null;
}""")
source="""int gv_flag;
void Mark(){
    libNtve_gf_CreatePingFacingAngle(PlayerGroupAll(),"Ping1",Point(1,2),Color(1,2,3),0.0,90.0);
    gv_flag=PingLastCreated();
}
"""+"//padding\n"*1024
assert check(source)
ping=vm.get("umsPingArrays")
owners=vm.get("umsActorOwners")
for expected in ("Ping1","Ping2","Ping1"):
    text=source.replace("Ping1",expected)
    before=ping(text,True)
    owners(text)
    assert ping(text,True)==before
    assert json.loads(before)==[["gv_flag",['"'+expected+'"',"0.0"],0]]
print("PASS shared AST reads, source edit, short and broken source eviction")

from ums_scenario.analysis.data_classes import data_inventory
sample="""void Choose(bool enabled) {
    int i;
    for(i=0;i<5;i+=1){
        if(enabled) {
            DialogCreate(1,2,3,4,5,true);
            DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
        }
    }
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeProgressBar);
}
"""
report=data_inventory({"custom.galaxy":sample})
signals=[s for s in report.splitlines() if s.startswith("ConditionalHandle")]
assert len(signals)==1,signals
assert "custom.galaxy:9" in signals[0] and "Choose -> DialogControlCreate" in signals[0] and "line 5" in signals[0],signals
safe=sample.replace("    int i;","    int i; DialogCreate(1,2,3,4,5,true);")
assert "ConditionalHandle" not in data_inventory({"safe.galaxy":safe})
print("PASS conditional dialog creation across loop exit, direct in-branch use and guaranteed outer constructor")

sources={"MapScript.galaxy":'void InitMap(){ Register(); TriggerCreate("OnDeath"); }',
         "triggers.galaxy":"""void Register(){
    TriggerAddEventUnitRegion(t,UnitRefFromUnit(EventUnit()),RegionFromId(13),true);
}
void OnDeath(){ EventUnit(); }
"""}
warnings=[s for s in data_inventory(sources).splitlines() if s.startswith("EventContextRisk")]
assert len(warnings)==1 and "triggers.galaxy:2" in warnings[0],warnings
assert "InitMap -> Register -> EventUnit" in warnings[0]
sources["helpers.galaxy"]="unit EventUnit(){return null;}"
assert "EventContextRisk" not in data_inventory(sources)
print("PASS initialization diagnostics follow direct includes, exclude registered callbacks and shadowed event functions")
