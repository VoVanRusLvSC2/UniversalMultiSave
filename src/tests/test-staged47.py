"""Reject false positives from timed QA map probes."""
from copy import deepcopy
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from staged_probe import compare
from game_probe import verify_opening
import xml.etree.ElementTree as ET


def observations():
    result={}
    for slot, stamp in enumerate((30,90,180),1):
        for phase,t in zip(("Before","Saved","Changed","Restored","Later"),(0,0,5,0,5)):
            result[str(slot)+phase]=dict(mission=str(stamp+t),slot=str(slot),error="",
                minerals="63" if phase=="Changed" else "100",gas="0",mask="1",fog="1",
                **{f"units{i}":"0" for i in range(16)})
    result["Final"]=result["Complete"]=dict(slot="3",error="")
    return result


baseline=observations()
assert compare(baseline)["discrepancies"]==[]
for phase,key,value in [("1Changed","minerals","101"),("2Restored","slot","1"),
                        ("2Restored","units0","2"),("1Restored","fog","0"),
                        ("3Restored","mask","0"),("3Later","mission","180"),
                        ("Final","error","incomplete")]:
    sample=deepcopy(baseline)
    sample[phase][key]=value
    assert compare(sample)["discrepancies"],(phase,key)
for phase in baseline:
    assert compare({k:v for k,v in baseline.items() if k!=phase})["discrepancies"]
print("PASS three stage probe rejects missing checkpoints, failed mutation, stalled time and ownership differences")


def opening(field):
    root=ET.Element("Bank")
    for section,t in zip(("Before","Saved","Advanced","Restored","Final"),(8,8,12,8,11)):
        row=ET.SubElement(root,"Section",name=section)
        for key,v in (("mission",str(t)),("error",""),(field,"1")):
            ET.SubElement(ET.SubElement(row,"Key",name=key),"Value",string=v)
    return root


for field in ("stage","slot"):
    fixture=opening(field)
    assert verify_opening(fixture)==[8,8,8,11]
    fixture.find("Section[@name='Advanced']/Key[@name='mission']/Value").set("string","8")
    try:
        verify_opening(fixture)
    except ValueError:
        pass
    else:
        raise AssertionError("flat clock falsely accepted")
print("PASS both slot labels accepted, no progress before rollback rejected")

sample=observations()
for phase in ("Before","Saved","Restored","Settled","Later","Changed"):
    sample["1"+phase+"Types"]={"P1_A":"2"}
sample["1RestoredTypes"]={"P1_B":"2"}
diff=compare(sample)
assert diff["discrepancies"]
assert diff["unitTypeDifferences"]=={"1Restored":{"P1_A":[2,0],"P1_B":[0,2]}}
print("PASS equal army counts cannot hide swapped unit types")

sample=observations()
for i in range(1,4):
    for phase,offset in zip(("Before","Saved","Changed","Restored","Later"),(17,17,38,17,18)):
        sample[str(i)+phase]["marker"]=str(i*100+offset)
assert not compare(sample)["discrepancies"]
sample["2Restored"]["marker"]="238"
assert compare(sample)["discrepancies"]
print("PASS independent scenario mutation and continuation checked even when the clock is paused")

from tempfile import TemporaryDirectory
from game_probe import script_failure
with TemporaryDirectory() as td:
    logs=Path(td)
    old=logs/"old ScriptError.txt"
    old.write_text("Script load failed: Old",encoding="utf-8")
    new=logs/"new ScriptError.txt"
    new.write_text("Trigger error",encoding="utf-8")
    assert not script_failure(logs,{old})
    failure="Script load failed: Code jump out of bounds"
    new.write_text("Header\n"+failure,encoding="utf-8")
    assert script_failure(logs,{old})==failure
print("PASS isolated probe ignores previous log and ordinary trigger errors")

from staged_probe import baseline as reference_run
clean="void InitMap () {\n    InitTriggers();\n}"
script=reference_run(clean,"Control47")
assert "ProbeControl47" in script and "UMS_" not in script and "PlayerModify" not in script
for invalid in [clean+clean,clean+"load_UMS(",clean.replace("InitTriggers","Other")]:
    try:
        reference_run(invalid,"Control47")
    except ValueError:
        continue
    raise AssertionError("invalid comparison source")
print("PASS isolated uninterrupted baseline rejects ambiguous and already modified maps")

ui=observations()
for phase in ("1Before","1Saved","1Restored"):
    ui[phase]["iconGray"]="0"
ui["1Changed"]["iconGray"]="1"
assert not compare(ui)["discrepancies"]
ui["1Restored"]["iconGray"]="1"
assert any("iconGray" in x for x in compare(ui)["discrepancies"])
del ui["1Restored"]["iconGray"]
assert any("iconGray" in x for x in compare(ui)["discrepancies"])
print("PASS custom probe fields cannot silently diverge or disappear after a rewind")

sample=observations()
for i in ("1","2","3"):
    for phase in ("Before","Saved","Restored","Settled","Changed","Later"):
        row=sample.setdefault(i+phase,{})
        sample[i+phase+"Types"]={f"P{j}_A":str(row[f"units{j}"]) for j in range(16)
                                 if int(row.get(f"units{j}",0))>0}
for phase in ("Before","Saved","Restored","Settled","Changed","Later"):
    sample["2"+phase]["units1"]="1"
    sample["2"+phase+"Types"]["P1_A"]="1"
assert not compare(sample)["discrepancies"],compare(sample)["discrepancies"]
del sample["2SavedTypes"]
assert "2 incomplete type census at Saved" in compare(sample)["discrepancies"]
print("PASS missing reference census cannot disable object type checks")

# Do not credit an action that never ran just because the state stayed equal.
quest=observations()
for phase in ("Before","Saved","Changed","Restored","Later"):
    quest["3"+phase]["progress"]="1"
checks={"3Saved":{"progress":"1","error":""},"3Changed":{"progress":"2"},
        "3Restored":{"progress":"1"},"3Later":{"progress":"2"}}
assert len(compare(quest,expectations=checks)["discrepancies"])==2
quest["3Changed"]["progress"]="2"
assert len(compare(quest,expectations=checks)["discrepancies"])==1
quest["3Later"]["progress"]="2"
assert not compare(quest,expectations=checks)["discrepancies"]
for invalid in [{},[],{"3Later":{}},{"3Saved":{"error":None}}]:
    try:
        compare(quest,expectations=invalid)
    except ValueError:
        continue
    raise AssertionError(invalid)
print("PASS optional assertions require an actual change and its replay after rollback")

assert not compare(quest,replay=["3.progress"])["discrepancies"]
for invalid in ("1", "3", None):
    quest["3Later"]["progress"]=invalid
    assert compare(quest,replay=["3.progress"])["discrepancies"]
quest["3Later"]["progress"]=quest["3Changed"]["progress"]="1"
assert compare(quest,replay=["3.progress"])["discrepancies"]
assert compare(quest,replay=["3.unknown"])["discrepancies"]
print("PASS repeated transitions reject unchanged, missing or different second results")

from staged_probe import instrument
fixture="void InitMap () { TriggerAddEventMapInit(gt_UMSStart); }"
assert "qa47Payload(" not in instrument(fixture,"Test")
assert "qa47Payload(member,phase);" in instrument(fixture,"Test",payload=True)
sample=observations()
assert compare(sample,payload=True)["discrepancies"]
for stage in "123":
    for phase in ["Before","Saved","Restored"]:
        sample[stage+phase+"Payload"]={"count":"0"}
for phase,tag in zip(["Before","Saved","Restored"],["4","4","5"]):
    sample["1"+phase+"Payload"]={"count":"1",tag:"33 2 Payload 1 move:0:1 5 7"}
assert not compare(sample)["discrepancies"]
for invalid in [{},{"count":"0"},{"count":"1","5":"33 2 Payload 1 move:0:1 5 8"}]:
    sample["1RestoredPayload"]=invalid
    assert compare(sample)["discrepancies"]
print("PASS optional payload probe checks destination, missing evidence and equivalent replacements")

for phase,target in [("Before","81"),("Saved","81"),("Restored","99")]:
    sample["1"+phase+"Payload"]={"count":"1","4":"33 2 Payload 2 attack:0:2 "+target+" move:0:1 81 99"}
    sample["1"+phase+"Refs"]={target:"7_Target_3"}
assert not compare(sample,payload=True)["discrepancies"]
sample["1RestoredRefs"]["99"]="8_Target_3"
assert compare(sample,payload=True)["discrepancies"]
print("PASS recreated targets match by checkpoint slot, type and owner without remapping coordinates")

delta=compare(sample,payload=True)["payloadDifferences"]["1Restored"]
assert list(delta["missing"])==["tag_33 2 Payload 2 attack:0:2 7_Target_3 move:0:1 81 99"]
assert list(delta["unexpected"])==["tag_33 2 Payload 2 attack:0:2 8_Target_3 move:0:1 81 99"]

from staged_probe import instrument
source="void InitMap () { TriggerAddEventMapInit(gt_UMSStart); }"
try:
    instrument(source,"Test47",regions=True)
except ValueError as exc:
    assert "region adapter" in str(exc)
else:
    raise AssertionError("driver needs a real adapter")
declarations="".join(f"{kind} {name}();\n" for kind,name in (
    ("void","UMSW_SaveRegion"),("region","UMSW_LoadRegion"),("bool","UMSW_ValidRegion"),("bool","uw47SameBankSession")))
probe=instrument(declarations+source,"Test47",regions=True,payload=True)
assert "RegionContainsPoint(qa47Held" in probe and "// @region-" not in probe
assert "qa47Payload(member,phase);" in probe
case=observations()
for slot in "123":
    case[slot+"Settled"]=case[slot+"Restored"].copy()
    for phase in ("Before","Saved","Changed","Restored","Settled","Later"):
        case[slot+phase].update(aliasMatch=str(int(phase!="Changed")),within=str(int(phase=="Changed")))
assert not compare(case,regions=True)["discrepancies"]
for field in ("aliasMatch","within"):
    broken=deepcopy(case)
    broken["2Settled"].pop(field)
    assert any("2Settled region" in e for e in compare(broken,regions=True)["discrepancies"])
print("PASS optional dynamic region probe checks identity and geometry through settling and continuation")

clock_data=observations()
for key in list(clock_data):
    if key[0].isdigit():
        clock_data[key+"Timers"]=dict(timerCount="1",timerOK="1",clocks="1",
            ticksWaveClock1=str(int(key.endswith(("Changed","Restored")))+2*int(key.endswith("Later"))),
            periodWaveClock1="17", WaveClock1="3" if key.endswith(("Changed","Later")) else "8")
result=compare(clock_data,clocks=True)
assert not result["discrepancies"]
assert result["clocks"]["1"]==dict(observed=1,registeredTimersVerified=1,ticksBefore=1,ticksAfter=1)
for phase,key,value in [("1Later","WaveClock1","3.125"),("2Restored","periodWaveClock1","18"),("1Later","ticksWaveClock1","3"),("2Saved","clocks","2"),
                         ("3Restored","timerOK","0"),("2Changed","WaveClock1","nan")]:
    bad=deepcopy(clock_data)
    bad[phase+"Timers"][key]=value
    assert compare(bad,clocks=True)["discrepancies"]
print("PASS timer census, partial readback and phase drift after first expiry")
bad=deepcopy(clock_data)
for phase,row in bad.items():
    if phase.endswith("Timers"):
        del row["periodWaveClock1"]
assert compare(bad,clocks=True)["discrepancies"]
completed=deepcopy(clock_data)
for phase in ("Saved","Changed","Restored","Later"):
    completed["1"+phase+"Timers"].update(leftA="0",pausedA="0",durationA="10",elapsedA="10")
assert not compare(completed,clocks=True)["discrepancies"]
for field in ("pausedA","durationA","elapsedA","leftA"):
    bad=deepcopy(completed)
    bad["1RestoredTimers"][field]="1"
    assert compare(bad,clocks=True)["discrepancies"]
print("PASS expired timer raw pause, remaining and logical elapsed and duration")
native=deepcopy(clock_data)
for phase,count in zip(("Before","Saved","Changed","Restored","Later"),(20,20,100,103,183)):
    native["1"+phase+"Native"]=dict(on0="1",exec0=str(count),eval0=str(count))
assert not compare(native,clocks=True)["discrepancies"]
for field,value in (("on0","0"),("eval0","184"),("exec0","182")):
    bad=deepcopy(native)
    bad["1LaterNative"][field]=value
    assert compare(bad,clocks=True)["discrepancies"]
del native["1SavedNative"]
assert compare(native,clocks=True)["discrepancies"]
print("PASS missing periods and native zero-period state, execution and evaluation drift")


from staged_probe import instrument
source="void InitMap () { TriggerAddEventMapInit(gt_UMSStart); }"
sample=instrument(source,"Clock47",clocks=True)
assert sample.count("void qa47Clocks(")==1 and sample.count('qa47Clocks(phase+"Timers")')==1
assert "qa47Clocks(" not in instrument(source,"Clock47")

from staged_probe import expected_mutation
custom = observations()
cost = {}
for key, sample in custom.items():
    if key in ("Final", "Complete"):
        continue
    sample["minerals"] = "100"
    sample["gas"] = "50" if key.endswith(("Changed", "Later")) else "100"
    cost[key] = {"gas": sample["gas"]}
assert compare(custom)["discrepancies"]
verify_cost = expected_mutation(cost, "gas")
assert not compare(custom, verify_cost, expectations=cost)["discrepancies"]
for phase in ("1Saved","2Changed","2Restored","3Later"):
    copy = deepcopy(custom)
    copy[phase]["gas"] = "49"
    assert compare(copy, verify_cost, expectations=cost)["discrepancies"]
    broken = deepcopy(cost)
    broken[phase].clear()
    try:
        expected_mutation(broken, "gas")
    except ValueError:
        pass
    else:
        raise AssertionError("missing exact value accepted")
try:
    expected_mutation({k:{"gas":"50"} for k in cost}, "gas")
except ValueError:
    pass
else:
    raise AssertionError("no mutation accepted")
print("PASS custom action requires exact change, rollback and identical replay in all slots")

from game_probe import stage_probe
from unittest.mock import patch, Mock
from tempfile import TemporaryDirectory

with TemporaryDirectory() as work:
    folder=Path(work)
    src=folder/"Original.SC2Map"
    src.write_bytes(b"original")
    bank=folder/"ProbeExample.SC2Bank"
    archive=Mock()
    with patch.dict(sys.modules, {"mpyq":archive}):
        read_script=archive.MPQArchive.return_value.read_file
        for bad in (b'// BankLoad("ProbeExample",1)', b'BankLoad("ProbeExample",2)',
                    b'BankLoad("ProbeOther",1)', b'BankLoad(name,1)', b''):
            read_script.return_value=bad
            try:
                stage_probe(src,folder,bank,True)
            except ValueError:
                pass
            else:
                raise AssertionError("incorrect probe accepted")
            assert not (folder/"GameTest.SC2Map").exists()
        read_script.return_value=b'BankLoad("ProbeExample", 1);'
        assert stage_probe(src,folder,bank,True)
        assert src.read_bytes()==(folder/"GameTest.SC2Map").read_bytes()==b"original"
print("PASS dedicated instrumented probe bank, unchanged source and rejected mismatches")
