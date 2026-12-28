"""Verify audio reference presence and payload before replacing the current world."""
import json
import re
import quickjs

from ums_scenario.fields import generate
from ums_scenario.parser.lexer import pairs, tokens
from ums_scenario.templates import sound_records
from ums_scenario.verification.sound_records import verify_sound_records


source = """
sound gv_voice;
sound[3][2] gv_effect;
void Play(int i, int j) {
    gv_voice=SoundLastPlayed();
    gv_effect[i][j]=SoundLastPlayed();
}
"""
adapter, report = generate(source, (), (), expanded=True)
assert report.count("SoundRecord50\t") == 2, report
assert report.count("Partial\tsound\t") == 2
assert "gv_effect[i0][i1]\t3,2" in report


def check(code, rows=report):
    stream = list(tokens(code))
    verify_sound_records(stream, pairs(stream), rows.splitlines())


check(adapter)
for old, new in [
    ('"I"+key', '"B"+key'),
    ('if (!UMSF50_SoundRecord(k))', 'if (false)'),
    ('UMSX_SoundSlot(gv_voice)', '0'),
    ('gv_effect[i0][i1]=UMSX_ReplayedSound', 'gv_effect[i0][0]=UMSX_ReplayedSound'),
    ('UMSX_Bind(24,TriggerCreate("UMS_AutoCheckFields"))', ''),
    ('while (i1<2)', 'while (i1<1)'),
]:
    assert old in adapter, old
    try:
        check(adapter.replace(old, new))
    except ValueError:
        continue
    raise AssertionError(old)

for bad in (report.replace("3,2","3,3"),report.replace("SoundRecord50","Missing")):
    try:
        check(adapter,bad)
    except ValueError:
        continue
    raise AssertionError(bad)

vm = quickjs.Context()
vm.eval("""
let bank={}, uxSoundCapacity=128;
function libA55E0401_gf_GuiGet(k){return bank[k] ?? "";}
function UMS_LoadInt(key){return parseInt(bank["I"+key],10)||0;}
const StringLength=s=>s.length, StringSub=(s,a,b)=>s.slice(a-1,b);
const IntToString=String, StringToInt=s=>parseInt(s,10);
const StringFind=(s,v)=>s.indexOf(v)+1, StringWord=(s,n)=>s.split(" ")[n-1]??"";
""")
js = re.sub(r"bool (\w+)\(string (\w+)\)", r"function \1(\2)", sound_records())
vm.eval(re.sub(r"(?m)^    (string|int) ", "    let ", js))


def accepts(data):
    return vm.eval('bank='+json.dumps(data)+';UMSF50_SoundRecord("ref")')


assert not accepts({})
for value in ["-1","0"]:
    assert accepts({"Iref":value})
for value in ["-2","129","00","1","1.0","", "n/a"]:
    assert not accepts({"Iref":value})

record = {"Iref":"128","IAudio25":"1","BFx25_127":"1","SFx25_127s":"DialogCue",
          "IFx25_127s":"-1","IFx25_127p":"16","FFx25_127v":"0","FFx25_127t":"0.00024",
          "BFx25_127at":"1","BFx25_127paused":"0","BFx25_127fromEnd":"1",
          "PFx25_127loc":"-34 0.4 5 270","FFx25_127h":"0","FFx25_127offset":"0.6"}
assert accepts(record)
for key in record:
    damaged = record.copy()
    del damaged[key]
    assert not accepts(damaged), key
for key, value in [("Iref","127"),("BFx25_127paused","2"),("FFx25_127t","1.234567"),
                   ("PFx25_127loc","2 3 4"),("IFx25_127s","-1x"),("FFx25_127v","524288")]:
    assert not accepts({**record,key:value})
for suffix in ["offset","fromEnd","loc","h"]:
    del record[next(k for k in record if k.endswith(suffix))]
record["BFx25_127at"]="0"
for i in range(100):
    record["BFx25_127paused"]=str(i%2)
    assert accepts(record)
    assert not accepts({**record,"BFx25_127":"0"})
