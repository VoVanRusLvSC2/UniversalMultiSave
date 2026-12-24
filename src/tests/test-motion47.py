"""Exercise placed region state without relying on a global variable."""
import re
from pathlib import Path
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET
import quickjs

from ums_scenario.compiler.regions import motion_runtime, region_motion_ids
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate

sample = "void Move(){RegionSetCenter(RegionFromId(7),Point(0.0,1.0));}"
with TemporaryDirectory() as tmp:
    path=Path(tmp)
    (path/"Regions").write_text('<Regions><region id="1"/><region id="7"/></Regions>')
    state=scan_scripts(ET.fromstring("<TriggerData/>"),sample,{},path)
    generated,report=generate(sample,[],[],expanded=True,scripts=state)
    assert "PlacedMotion\tregion\t1" in report,report
    for phase in range(3):
        assert generated.count(f"UMSF47_RegionMotion({phase})")==1,phase
    assert state.motion_ids==(7,)
    assert region_motion_ids([sample,sample.replace("(7)", "(1)")],(7,1))==(1,7)
    assert region_motion_ids([sample.replace("(7)", "(9)")],(7,1))==()
    assert region_motion_ids([sample.replace("(7)", "(Index())")],(7,1))==(1,7)
    assert not region_motion_ids(['// '+sample],(1,7))
    assert not region_motion_ids([sample+'void RegionSetCenter(region r,point p){}'],(1,7))
    assert region_motion_ids(["", "void A(region r){RegionAttachToUnit(r,null,null);}"],(7,1))==(1,7)

ids=tuple(i*3+1 for i in range(736))
src=motion_runtime(ids)
verify_worker(src)
src=re.sub(r'^(?:int|bool) (\w+)\(int ',r'function \1(',src,flags=re.M)
src=re.sub(r'^    (?:int|bool|point|region|string) ','    let ',src,flags=re.M)
vm=quickjs.Context()
vm.eval("""
let areas={},bank={},calls=0;
function RegionFromId(i){if(!areas[i])throw Error("manifest "+i);return areas[i];}
function Point(x,y){return {x,y};}
function PointGetX(p){return p.x;}
function PointGetY(p){return p.y;}
function RegionGetAttachUnit(r){return r.unit;}
function RegionAttachToUnit(r,u,p){r.unit=u;}
function RegionGetOffset(r){return r.p;}
function RegionSetOffset(r,p){if(!r.frozen)r.p=p;}
function IntToString(i){return String(i);}
function UMS_SaveInt(k,v){bank[k]=v;}
function UMS_LoadInt(k){return bank[k]||0;}
function libA55E0401_gf_GuiGet(k){return bank[k]||"";}
function UMS_RegionState(k,a,save){
 calls++;
 if(save)bank["P"+k]=JSON.stringify(a);
 else Object.assign(a,JSON.parse(bank["P"+k]));
}
"""+src)
assert vm.eval("""
for(let i=0;i<736;i++)areas[i*3+1]={unit:null,p:Point(0,0)};
areas[1].unit=18;areas[88].p=Point(-4,7);areas[91].p=Point(2,1);areas[2206].p=Point(1,2);
if(!UMSF47_RegionMotion(0)||calls!==4||Object.keys(bank).length!==29)throw Error("sparse");
for(let i=0;i<100;i++){
 areas[1].unit=null;areas[4].unit=15;areas[4].p=Point(5,2);
 areas[88].p=Point(1,1);areas[91].p=Point(3,3);areas[2206].p=Point(0,0);
 if(!UMSF47_RegionMotion(1)||areas[4].unit!==15||areas[4].p.x!==5)throw Error("preflight");
 if(!UMSF47_RegionMotion(2)||areas[1].unit!==18||areas[4].unit!==null||areas[4].p.x!==0||
 areas[88].p.x!==-4||areas[91].p.y!==1||areas[2206].p.y!==2)throw Error("restore");
}
areas[4].frozen=true;areas[4].p=Point(3,3);
if(UMSF47_RegionMotion(2))throw Error("ignored write");
let saved=bank.rm47g720;bank.rm47g720=65537;
if(UMSF47_RegionMotion(1))throw Error("excess bit");
delete bank.rm47g720;
if(UMSF47_RegionMotion(1))throw Error("missing mask");
bank.rm47g720=saved;delete bank.Prm47p88;
!UMSF47_RegionMotion(1)
""")
print("PASS direct region motion x100 across 736 sparse IDs, zero offsets, detach and failed writes")

import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_region_motion
from ums_scenario.parser.lexer import tokens,pairs

def verify(src):
    stream=list(tokens(src))
    return verify_region_motion(stream,pairs(stream),report.splitlines(),(1,7))

assert verify(generated)==1
for bad in (generated.replace("slot+7","slot+8"),
            generated.replace("UMSF47_RegionMotion(2)", "UMSF47_RegionMotion(0)"),
            generated.replace("UMSF47_RegionMotion(1)", "true")):
    try:
        verify(bad)
    except ValueError:
        pass
    else:
        raise AssertionError("altered projection accepted")
print("PASS packaged region manifest, preflight, save and restore phases")
