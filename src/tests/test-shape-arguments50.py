"""An async worker must preserve its own region when the producer runs again."""
from xml.etree import ElementTree

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.analysis.call_graph import functions
from ums_scenario.analysis.region_readers import map_readers
from ums_scenario.compiler.custom import action_body
from ums_scenario.compiler.worker import wait_worker
from ums_scenario.fields import generate

sample = """
struct Terrain {region[5] cells;};
Terrain gv_level;
region gv_inbox;
void Send(region r) {gv_inbox=r;}
void Prepare(int i) {
    gv_level.cells[i]=RegionCircle(Point(i,2),1.25);
    Send(gv_level.cells[i]);
}
bool Worker(bool testConds,bool runActions){
    region current=gv_inbox;
    while(libNtve_gf_UnitInRegion(null,current)){
        RegionGetCenter(current);
        Wait(0.0,c_timeGame);
    }
    return true;
}
"""

def read(src, extra=""):
    return scan_scripts(ElementTree.fromstring("<TriggerData/>"), extra, {"geometry": src})


for form, creation, encoding, flag in (
        ("RegionCircle", "RegionCircle(Point(i,2),1.25)", "localcircle", "true"),
        ("RegionRect", "RegionRect(i,2,12,16)", "localrect", "false")):
    source = sample.replace("RegionCircle(Point(i,2),1.25)", creation)
    state = read(source)
    assert state.private_shapes == {"gv_level.cells[]": form, "gv_inbox": form}, state.private_shapes
    assert state.shape_inputs == {"gv_inbox": encoding}
    code, report = generate("", [], [], expanded=True, scripts=state)
    assert "Partial\t" not in report, report[:900]
    for path in ("gv_inbox", "gv_level.cells[i0]"):
        assert f"UMSF47_SaveShape(k,{path},{flag})" in code
        assert f"{path}=UMSF47_RebuildShape(k,{flag},{path})" in code
    body = action_body(next(fn for fn in functions(source) if fn.name == "Worker"), unguarded=True)[1]
    worker, count, kinds = wait_worker("TriggerGetCurrent()", body, 1, source,
        readers=map_readers(functions(source)), shape_inputs=state.shape_inputs)
    assert count and kinds.get(encoding)==1 and not kinds.get("region"), kinds
    assert "uwData"+encoding+"1" in worker

for change in (
        "gv_inbox=RegionEntireMap();", "Send(RegionEntireMap());", "Unknown(gv_level.cells[0]);",
        "if(gv_inbox==gv_level.cells[1]){return;}", "RegionAddRegion(gv_inbox,RegionEntireMap());",
        "gv_level.cells[2]=RegionRect(0,0,2,2);", "Store(gv_inbox);", "Replace(gv_level);",
        "Terrain gv_level; Send(gv_level.cells[0]);", "Register(\"Send\");"):
    assert not read(sample+"void Other(){"+change+"}").shape_inputs, change
for extra in ("void Other(){Send(null);}", "void F(){Use(gv_inbox);}", "void Bad(){Store(gv_level);}"):
    assert not read(sample, extra).shape_inputs
for change in ("if(current==gv_inbox){return true;}", "Store(current);",
               "current=RegionEntireMap();", "RegionAttachToUnit(current,null,null);"):
    assert not read(sample.replace("RegionGetCenter(current);",change)).shape_inputs, change
print("PASS private region values survive indexed producer, async inbox and independent wait frame")
