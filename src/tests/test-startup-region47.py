"""Reuse single-writer regions even across fresh runtime handles."""
import xml.etree.ElementTree as ET
import re
import quickjs

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.compiler.regions import _region_keys, field_regions, region_runtime
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index

sample="""
struct Slot { region area; };
Slot gv_slot;
region gv_alias;
void Hold(region r){ gv_alias=r; }
void Setup(){gv_slot.area=RegionCircle(Point(-1.0,2.0),5.0);}
void InitMap(){Setup();Hold(gv_slot.area);}
"""

def scan(src, extra=None):
    return scan_scripts(ET.fromstring("<TriggerData/>"),src,extra or {})

state=scan(sample)
anchors=state.startup_regions
assert anchors==( ("gv_slot.area","RegionCircle(Point(-1.0,2.0),5.0)"), ),anchors
code,report=generate(sample,[],[],expanded=True,scripts=state)
assert "Supported\tregion\tgv_slot.area" in report,report
assert "UMS_LoadInt(k)==UMSF47_RegionKey(gv_slot.area)" in code
assert "UMSF47_RegionKey(gv_slot.area)<=1" in code
for bad in ("void Change(){gv_slot.area=null;}", "void Copy(Slot other){gv_slot=other;}",
            "void Use(){Slot other;other=gv_slot;}", "void Repeat(){Setup();}",
            "void Shadow(region gv_slot){}", "point Point(fixed x,fixed y){return null;}"):
    assert not scan(sample+bad).startup_regions,bad
assert not scan(sample.replace("5.0","RandomFixed(1.0,2.0)")).startup_regions
assert not scan(sample,{"helpers":"void Clear(){gv_slot.area=null;}"}).startup_regions
changed=sample+"void Extend(){RegionAddRegion(gv_alias,gv_slot.area);}"
assert "Partial\tregion\tgv_slot.area" in generate(changed,[],[],expanded=True,scripts=scan(changed))[1]

ids=(2,2147483645)
for runtime in (field_regions,region_runtime):
    assert "if (key==2147483646) { return gv_slot.area; }" in runtime(ids,anchors)
js=_region_keys(ids,anchors).replace("@checkDynamic","").replace("int[16] uwRecentRegionKey;","let uwRecentRegionKey=Array(16).fill(0);").replace("int uwRegionCursor;","let uwRegionCursor=0;")
js=re.sub(r"(?m)^(?:int|region|bool) (UMSW_\w+)\((?:int|region) (\w+)\)",r"function \1(\2)",js)
js=js.replace("int ","let ")
vm=quickjs.Context()
vm.eval("let gv_slot={area:{}};function RegionFromId(i){return i;}"+js)
assert vm.eval("UMSW_RegionKey(null)===1 && UMSW_RegionKey(2147483645)===2147483647")
assert vm.eval("!UMSW_ValidRegion(0) && !UMSW_ValidRegion(3)")
vm.eval("let saved=UMSW_RegionKey(gv_slot.area);")
for _ in range(100):
    assert vm.eval("gv_slot.area={}; UMSW_RegionValue(saved)===gv_slot.area && UMSW_RegionKey(gv_slot.area)===saved")
assert vm.eval("gv_slot.area=null; !UMSW_ValidRegion(saved)")
print("PASS startup region alias x100, collisions, invalid bindings and AST exclusions")

other="""
struct Others { region[4] corners; };
Others gv_others;
void Modify(){
    gv_others.corners[0]=RegionRect(1,2,3,4);
    RegionAddRegion(gv_others.corners[0],gv_slot.area);
}
"""
assert not scan(sample+other).mutable_geometry
for change in ("void Copy(){gv_others.corners[1]=gv_alias;}",
               "void Replace(Others o){gv_others=o;}",
               "void Add(region r){RegionAddRegion(r,gv_slot.area);}"):
    assert scan(sample+other+change).mutable_geometry,change
assert scan(sample+other,{"extra":"void Change(){gv_others.corners[2]=gv_alias;}"}).mutable_geometry
assert scan(sample,{"extra":"void Change(region a){RegionAddRegion(a,a);}"}).mutable_geometry
print("PASS disjoint additive geometry and conservative aliases through arrays and includes")

wrapper='include "Library"\nvoid InitMap(){Boot();}'
library=sample.replace("InitMap","Boot")
assert scan(wrapper,{"Library":library}).startup_regions==anchors
assert not scan(wrapper,{"Library":library,"Other":"void Again(){Boot();}"}).startup_regions
assert not scan(wrapper,{"Library":library,"Other":"void Clear(){gv_slot.area=null;}"}).startup_regions
print("PASS startup ownership spans the editor wrapper and reachable libraries")

import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_startup_regions, tokens, pairs

def check_tables(text,manifest=ids):
    stream=list(tokens(text))
    return verify_startup_regions(stream,pairs(stream),report.splitlines(),manifest)
packed=field_regions(ids,anchors)+region_runtime(ids,anchors)
assert check_tables(packed)==1
for bad in (packed.replace("key==2147483646","key==7",1),
            packed.replace("return 2147483646;", "return 1;",1),
            packed.replace("return gv_slot.area;", "return gv_alias;",1),
            packed.replace("UMSW_FindPlaced","Other")):
    try:
        check_tables(bad)
    except ValueError:
        continue
    raise AssertionError("accepted inconsistent startup region table")
print("PASS packed startup identity tables reject altered field and wait routes")

# The shared traversal must retain string references, repeated calls and
# the order of writes through a placed region and a constructed shape.
mixed = """
region gv_a;
region gv_b;
void Setup(){gv_a=RegionRect(1,2,3,4);gv_b=RegionFromId(7);}
void InitMap(){Setup();}
"""
initial = index(mixed)
assert initial["startupRegions"] == [["gv_a", "RegionRect(1,2,3,4)", True]]
assert initial["placedOrigins"][0][:2] == ["gv_b", [7]]
for extra in ('void Unknown(){Use("Setup");}', 'void Other(){Setup();}'):
    assert not index(mixed + extra)["startupRegions"]
mutated = index(mixed + "void Mutate(){RegionAddRegion(gv_a,gv_b);}")
assert mutated["startupRegions"] == [["gv_a", "RegionRect(1,2,3,4)", False]]
assert not mutated["placedOrigins"]
assert mutated["privateShapes"] == [["gv_a", "RegionRect", ["RegionAddRegion/2/0"]]]
print("PASS shared region index preserves callback escapes, writer order and placed IDs")
