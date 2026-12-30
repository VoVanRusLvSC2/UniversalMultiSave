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


# Comments, string examples and an unrelated field write cannot manufacture
# another registration. A second write to the real handle can.
from ums_scenario.native import core
binding = 'trigger listener; void Bind(){listener=TriggerCreate("OnReady"); data.listener=null;}'
assert core.CallbackIndex(binding).single_registration("listener","OnReady")
assert not core.CallbackIndex(binding).single_registration("listener","Other")
assert not core.CallbackIndex(binding+"void Clear(){listener=null;}").single_registration("listener","OnReady")

head = '/*\ninclude "TriggerLibs/NativeLib"\n*/\ninclude "TriggerLibs/NativeLib" // 🟩\n'
example = head + 'void Use(){\n// Global Structures\n TriggerCreate(Pick());\n}\n'
tree = ET.fromstring("<TriggerData><Root/></TriggerData>")
notes=[]
patched, watched = instrument_dynamic(tree,example,{},set(),notes)
assert watched and patched.startswith(head)
assert patched.count("UMSW_WatchCreate(Pick())")==1 and notes[0].endswith("MapScript.galaxy:7")

# A failed editor transaction must not modify a previously validated include.
tree = ET.fromstring("<TriggerData/>")
external={"Callbacks.galaxy":source}
notes=[]
try:
    instrument_dynamic(tree,"",external,{"unsafe"},notes)
except ValueError as exc:
    assert "Missing editor root" in str(exc)
else:
    raise AssertionError("an absent editor root must reject installation")
assert external["Callbacks.galaxy"]==source and not notes
print("PASS global import boundaries, exact trigger identity and atomic GUI changes")

# Do not merge a user include named like the export with the map source.
tree = ET.fromstring("<TriggerData><Root/><Element><ScriptCode>TriggerDestroy(t);</ScriptCode></Element></TriggerData>")
path = Path("MapScript.galaxy")
external = {path: "void Clear(){TriggerDestroy(t);}"}
export = "// 🟢\n// Global Structures\nvoid Create(){TriggerCreate(Pick());}"
notes = []
result, watched = instrument_dynamic(tree, export, external, set(), notes)
assert watched and "UMSW_WatchCreate(Pick())" in result
assert "UMSW_WatchDestroy(t)" in external[path] and "void Clear()" not in result
assert len(notes) == 1 and notes[0].endswith("MapScript.galaxy:3")
assert tree.find("Element/ScriptCode").text == "UMSW_WatchDestroy(t);"
print("PASS dynamic plan keeps export and include identity separate and preserves line offsets")

# Earlier successful local compilation cannot leak changes if installing
# the dynamic observer fails at the end of the same editor pass.
from ums_scenario.compiler.dynamic import WATCH_ID
from ums_scenario.waits import expand_waits
from ums_scenario.editor_transaction import apply

document = ET.fromstring(f'<TriggerData><Root/><Element Type="CustomScript" Id="{WATCH_ID}">'
                         '<ScriptCode>void Other() {{}}</ScriptCode></Element></TriggerData>')
include = Path("delayed.galaxy")
before = """trigger h;
bool Pay(bool testConds,bool runActions){
    if (!runActions) {return true;}
    Wait(1.0,c_timeGame);
    Grant(3);
    return true;
}
void Register(){h=TriggerCreate("Pay");}"""
files = {include: before}
saved = ET.tostring(document)
try:
    expand_waits(document, "void Late(){TriggerCreate(Pick());}", local_files=files)
except ValueError as exc:
    assert "guard ID collision" in str(exc), exc
else:
    raise AssertionError("an occupied dynamic observer ID must reject all changes")
assert files[include] == before and ET.tostring(document) == saved
document.find("Element").set("Id", "Author")
_, runtime, _ = expand_waits(document, "void Late(){TriggerCreate(Pick());}", local_files=files)
assert "UMSW_Run1();" in files[include] and runtime.count("Grant(3);")==1

document = ET.fromstring('<T><Element><ScriptCode>A</ScriptCode><ScriptCode>B</ScriptCode></Element></T>')
try:
    apply(document, [([], [], None, "<Other/>")], [(0,0,"A","new"), (0,1,"stale","new")])
except ValueError as exc:
    assert "Stale" in str(exc)
else:
    raise AssertionError("a stale XML edit was accepted")
assert document.find("Element/ScriptCode").text == "A" and document.find("Other") is None
print("PASS dynamic observer rejects collisions and stale scripts without leaking local rewrites")
