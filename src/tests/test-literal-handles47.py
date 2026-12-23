"""Only materialize constructors with proven immutable arguments and no escaping uses."""
import xml.etree.ElementTree as ET
from pathlib import Path
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index

source = """
transmissionsource voice;
wavetarget aim;
aifilter query;
waveinfo info;
void Init(){
    voice = TransmissionSourceFromMovie("intro",true);
    aim = AIWaveTargetPoint(Point(2.0,3.0));
    query = AIFilter(2);
    info = AIWaveInfoCreate();
}
"""
root=ET.fromstring("<TriggerData><Root/></TriggerData>")
def scan(code, extra=""):
    return scan_scripts(root,extra,{Path("lib.galaxy"):code})

state=scan(source)
assert set(state.literal_handles)=={"voice","aim","query","info"},state.literal_handles
code,report=generate(source,[],[],expanded=True,scripts=state)
assert not index(code)["errors"],index(code)["errors"][:2]
assert "Unsupported" not in report,report
assert code.count("Invalid constructor phase")==4
for name,recipe in state.literal_handles.items():
    assert code.count(f"{name}={recipe};")==1
    assert f"{name}=null;" in code
for bad in ("voice = Other();", "Copy(voice);", "TransmissionSourceSetPauseAllowed(voice,true);",
            "voice = TransmissionSourceFromMovie(GetName(),true);",
            'voice = TransmissionSourceFromMovie("new",false);'):
    assert "voice" not in scan(source+"void Change(){"+bad+"}").literal_handles
assert "aim" not in scan(source,"void Mutate(){AIWaveTargetClearWaypoints(aim);}").literal_handles
assert "query" not in scan(source.replace("AIFilter(2)","AIFilter(RandomInt(1,2))")).literal_handles
assert "info" not in scan(source+"void Escape(){AIWaveInfoAdd(info,1,1);}").literal_handles
print("PASS immutable source, filter, wave descriptor and target, rejecting mutation, cross-file escape and dynamic operands")

derived="""
actorscope scope;
wave raid;
unit captain;
void Init(){
    scope=ActorScopeFromUnit(captain);
    raid=AIUnitGetWave(captain);
}
"""
state=scan(derived)
assert state.unit_handles=={"scope":"captain","raid":"captain"},state.unit_handles
code,report=generate(derived,[],[],expanded=True,scripts=state)
assert "Unsupported" not in report,report
assert not index(code)["errors"],index(code)["errors"][:2]
assert "UMS47_WaveMatches(raid,k)" in code
assert code.index("captain=UMS_LoadUnit(k)")<code.index("scope=ActorScopeFromUnit(captain)")
assert "captain==UMS_LoadUnit(k)" in code
assert "raid" not in scan(derived+"void Change(){AIWaveDelete(raid);}").unit_handles
assert "scope" not in scan(derived+"void Move(){ActorScopeKill(scope);}").unit_handles
assert "scope" not in scan(derived+"void Escape(){Copy(scope);}").unit_handles
assert not scan(derived.replace("void Init()","void Init(unit captain)")).unit_handles
assert not scan(derived,"void Other(){Touch(captain);}").unit_handles
print("PASS AST owner-bound scope and wave, identity after unit remap and wave membership verification")

assert "scope" not in scan(derived+"void Swap(){captain=Other();}").unit_handles
assert "scope" not in scan(derived+"void Swap(){captain=Other();Wait(1,0);scope=ActorScopeFromUnit(captain);}").unit_handles
assert "scope" in scan(derived+"void Swap(){captain=Other();scope=ActorScopeFromUnit(captain);}").unit_handles
assert "ActorScopeFromUnit(captain)!=scope" not in code
print("PASS opaque actor scope equality replaced by paired owner-write proof")
