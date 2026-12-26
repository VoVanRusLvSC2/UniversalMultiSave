"""Repeated listeners must refer to the same constructed shape in AST order."""
from ums_scenario.frontend.recovery_ast import region_batches

source = """void SetUp() {
    if ((gv_stage.first == true)) {
        gv_stage.pad = RegionRect(-1.0,2.0,3.0,4.0);
        RegionAddRegion(gv_stage.pad, RegionCircle(Point(2.0,3.0),4.0));
        TriggerAddEventUnitRegion(gt_Left,null,gv_stage.pad,true);
        TriggerAddEventUnitRegion(gt_Right,null,gv_stage.pad,false);
        gv_stage.first = false;
    }
}
"""
ops = [
    ["create","gv_stage.pad","rect","-1.0","2.0","3.0","4.0"],
    ["union","gv_stage.pad","circle","2.0","3.0","4.0"],
    ["bind","gv_stage.pad","gt_Left","true"],
    ["bind","gv_stage.pad","gt_Right","false"],
    ["clear","gv_stage.first"],
]
assert region_batches(source)==[["SetUp",2,ops]]
for bad in ("Wait(1,c_timeGame);", "gv_stage.pad=RegionRect(1,2,3,4);",
            "TriggerAddEventUnitRegion(gt_Target,null,gv_other,true);"):
    assert not region_batches(source.replace("RegionAddRegion(",bad+"RegionAddRegion("))
for bad in (source.replace("gv_stage.first = false;",""),source.replace("-1.0","Amount()"),
            source.replace("null,","gv_unit,"),source.replace("null,gv_stage.pad","null,gv_other")):
    assert not region_batches(bad)
print("PASS conditional region batch retains shared identity and listener order")

from pathlib import Path
from xml.etree import ElementTree
from ums_scenario.analysis.globals import scan_scripts
import json
for main,files,name in [(source,{},"MapScript.galaxy"),("",{Path("zones.galaxy"):source},"zones.galaxy")]:
    result=scan_scripts(ElementTree.fromstring("<TriggerData><Root/></TriggerData>"),main,files)
    batch,=[line for line in result.warnings if line.startswith("RegionBatch49")]
    _,location,owner,recipe=batch.split("\t")
    assert (location,owner,json.loads(recipe))==(name+":2","SetUp",ops)
