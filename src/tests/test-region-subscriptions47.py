"""Static anonymous region subscriptions retain the shape built at startup."""
import re
import sys
from pathlib import Path
import quickjs

from ums_scenario.analysis.globals import ScriptState
from ums_scenario.frontend.recovery_ast import permanent_triggers,verify_worker
from ums_scenario.fields import generate
from ums_scenario.templates import galaxy
from ums_scenario.presentation import observed_calls

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_region_bindings,tokens,pairs

circle="RegionCircle(RegionGetBoundsMin(RegionFromId(23)), 3.5)"
rect="RegionRect("+",".join(f"PointGet{axis}(RegionGetBounds{edge}(RegionFromId({key})))"
                         for edge,key in (("Min",23),("Max",53)) for axis in "XY")+")"
def sample(shape):
    return """
trigger gt_watch;
bool Respond(bool testConds,bool runActions){ return true; }
void InitMap() {
    gt_watch=TriggerCreate("Respond");
    TriggerAddEventUnitRegion(gt_watch,null,"""+shape+""",false);
}
"""
def proof(src):
    out={}
    result=permanent_triggers(src,region_ids=(23,53),region_events=out)
    assert set(out)<=set(result)
    return out

for shape in (circle,rect):
    src=sample(shape)
    assert proof(src)=={"gt_watch":[shape.replace(" ",""),"false"]}
    assert not permanent_triggers(src,region_ids=(23,53))
    assert not permanent_triggers(src,region_ids=(53,),region_events={})
    for invalid in [
        src.replace("RegionFromId(23)","RegionFromId(Get())"),
        src.replace("gt_watch,null","gt_watch,Other()"),
        src.replace("false);","true);TriggerAddEventMapInit(gt_watch);"),
        src+"void f(){Store(EventUnitRegion());}",
        src+"void f(){RegionLastCreated();}",
        src+"void f(){TriggerDestroy(gt_watch);}",
        src+"point RegionGetBoundsMin(region r){return null;}",
        src+"void f(funcref<Respond> RegionFromId){}",
        src+"region RegionFromId(int i){return null;}",
    ]:
        assert not proof(invalid), invalid
    script=ScriptState()
    script.region_ids=(23,53)
    code,report=generate(src,(),(),expanded=True,scripts=script)
    verify_worker(code)
    assert "EventRegionBinding\tgt_watch\tRespond\t" in report and "Supported\ttrigger\tgt_watch" in report
    compiled=observed_calls(src)+code
    def audit(text):
        stream=list(tokens(text))
        return verify_region_bindings(stream,pairs(stream),report.splitlines())
    assert audit(compiled)==1
    name=shape.split("(")[0]
    wrapped=compiled.replace(name+"(", "UMSR47_"+name+"(")
    vision=galaxy("VisionOwners")
    assert audit(vision+wrapped)==1
    for bad in ["",vision.replace("return area;","return null;"),
                vision.replace("center,radius","center,1.0").replace("x,y,right,top","x,y,top,right"),
                vision+vision]:
        try:
            audit(bad+wrapped)
        except ValueError as exc:
            assert "region event" in str(exc)
        else:
            raise AssertionError("unverified vision wrapper")
    for old,new in [
        ("RegionFromId(23)","RegionFromId(53)"),
        ("UMSX_TriggerAddEventUnitRegion","TriggerAddEventUnitRegion"),
        ("RegionGetBoundsMin(","RegionGetBoundsMax("),
        ('UMSX_EventRegionSnapshot(k,gt_watch,"Respond",false)','true'),
        ('UMSX_EventRegionSnapshot(k,gt_watch,"Respond",true)','false'),
        (",false);\n}",",true);\n}"),
    ]:
        assert old in compiled
        try:
            audit(compiled.replace(old,new))
        except ValueError as exc:
            assert "region event" in str(exc)
        else:
            raise AssertionError(old)
assert not proof(sample(circle.replace("3.5","0.0")))
assert not proof(sample(rect.replace("PointGetX(","Unknown(")))
print("PASS region registration requires a private immutable shape, verified manifest, observer and matching preflight")

tracked=(Path(__file__).resolve().parents[1]/"mod/Tracked.galaxy").read_text("utf8")
body=tracked[tracked.index("void UMSX_TriggerAddEventUnitRegion"):tracked.index("// Range subscriptions retain")]
body=re.sub(r"(?m)^(?:void|bool) (UMSX_\w+)\(([^)]*)\)",lambda m:
    "function "+m[1]+"("+",".join(p.split()[-1] for p in m[2].split(","))+")",body)
body=re.sub(r"(?m)^    (?:int|string|region|point) ","    let ",body)
ctx=quickjs.Context()
ctx.eval("""
let db={},bank={},calls=0;
function TriggerGetFunction(t){return t.callback;}
function DataTableValueExists(_,k){return k in db;}
function get(_,k){return db[k];}
function store(_,k,v){db[k]=v;}
const DataTableGetTrigger=get,DataTableSetTrigger=store,DataTableGetBool=get,DataTableSetBool=store;
const DataTableGetRegion=get,DataTableSetRegion=store;
function TriggerAddEventUnitRegion(t,f,r,b){calls++;}
function UMS_SaveString(k,v){bank[k]=v;}
function UMS_LoadString(k){return bank[k]??"";}
const FixedToString=(v,n)=>v.toFixed(n);
const PointGetX=p=>p[0],PointGetY=p=>p[1],RegionGetBoundsMin=a=>a.low,RegionGetBoundsMax=a=>a.high;
function check(b){if(!b)throw Error('assert');}
"""+body+"""
function register(x,enter){
    const t={callback:'Respond'};
    UMSX_TriggerAddEventUnitRegion(t,null,{low:[x,-2],high:[15,19]},enter);
    return t;
}
function io(t,save=false){return UMSX_EventRegionSnapshot("B",t,"Respond",save);}
for(let i=0;i<100;i++){
    const a=register(1,true);
    check(io(a,true) && io(a) && io(a));
    const b=register(1,true);
    check(!io(a) && io(b));
    check(!io(register(1.000244140625,true)) && !io(register(1,false)));
    UMSX_TriggerAddEventUnitRegion(b,null,{low:[1,-2],high:[15,19]},true);
    check(io(b));
    UMSX_TriggerAddEventUnitRegion(b,null,{low:[1,-2],high:[15,19]},true);
    check(!io(b) && !io(b,true));
}
check(calls===600);
const t=register(1,true);
check(db["UMS.eventRegion.RespondEnter"]===true);delete db["UMS.eventRegion.RespondEnter"];check(!io(t));
delete bank.BEventArea;check(!io(register(1,true)));
""")
print("PASS region registration x100 reuses the actual owner and rejects changed bounds, direction, duplicates and omissions")
