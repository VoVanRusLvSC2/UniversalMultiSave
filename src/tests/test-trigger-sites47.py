"""Native trigger calls are changed only at Recovery callee spans."""
from pathlib import Path
import xml.etree.ElementTree as ET
import sys

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from ums_scenario.compiler.dynamic import instrument_dynamic
from ums_scenario.frontend.recovery_ast import trigger_sites

source = """// 🙂 TriggerCreate(no)
trigger t = TriggerCreate("stable");
void f(){
    string msg="TriggerDestroy(t)";
    /* TriggerCreate(no) */ TriggerDestroy(TriggerCreate(Pick()));
    TriggerCreate("unsafe");
}
"""
rows, _ = trigger_sites(source)
assert len(rows) == 4 and rows[0][2]=="stable"
assert all(source.startswith(name,at) for at,name,_ in rows)
xml = ET.fromstring("<TriggerData><Root/><Element><ScriptCode>TriggerDestroy(t);</ScriptCode></Element></TriggerData>")
report=[]
files={"external.galaxy":source}
code, watched = instrument_dynamic(xml,"",files,{"unsafe"},report)
assert watched and len(report)==2
assert "external.galaxy:5" in report[0] and "external.galaxy:6" in report[1]
result = files["external.galaxy"]
assert "UMSW_WatchDestroy(UMSW_WatchCreate(Pick()))" in result
assert 'TriggerCreate("stable")' in result and 'UMSW_WatchCreate("unsafe")' in result
assert 'string msg="TriggerDestroy(t)"' in result and "/* TriggerCreate(no) */" in result
assert xml.find("Element/ScriptCode").text=="UMSW_WatchDestroy(t);"
files={"user.galaxy":"trigger TriggerCreate(string v){ return null; }"}
code, watched = instrument_dynamic(ET.fromstring("<TriggerData><Root/></TriggerData>"),source,files,set(),[])
assert not watched and code==source
print("PASS AST trigger lifecycle calls preserve nested arguments, custom functions, snippets and Unicode")

late='void f(){ if (ready) { return; } int n=2; TriggerCreate(Select(n)); }'
assert trigger_sites(late)[0] == ((late.index("TriggerCreate"),"TriggerCreate",None),)
