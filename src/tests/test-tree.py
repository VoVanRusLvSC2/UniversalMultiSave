"""Real Recovery AST ranges, trigger ownership, transitive calls and loop effects."""
from ums_scenario.frontend.recovery_ast import parse_tree
from ums_scenario.analysis.call_graph import functions, suspending
from ums_scenario.analysis.liveness import live_after_wait

s = """// 😀 Unicode
void helper() { Wait(1.0, c_timeGame); }
bool handler(bool a, bool b) {
    if (a && check(table[fn(1)])) { helper(); }
    return true;
}
void init() { trigger t = TriggerCreate("handler"); }
"""
tree = parse_tree(s, True)
assert not tree['errors']
for i, (start,end,parent,kind,owner,line) in enumerate(tree['nodes']):
    if parent >= 0:
        a,b = tree['nodes'][parent][:2]
        assert parent < i and a <= start <= end <= b
assert all(s[a:b].startswith(name) for a,b,_,name,_ in tree['calls'])
assert [n for a,b,_,n,_ in tree['calls']] == ['Wait','check','fn','helper','TriggerCreate']
assert tree['triggers'][0]['callback'] == 'handler' and tree['triggers'][0]['handle'] == 't'
from ums_scenario.analysis.call_graph import custom_entries
init = 'trigger T; void init(){ T=TriggerCreate("handler"); TriggerAddEventMapInit(T); }'
assert list(custom_entries(init, {"handler"})) == [("T", "handler", 1)]
assert parse_tree(init)["triggers"][1]["handle"] == "T"
assert suspending(list(functions(s))) == {'handler','helper'}
assert parse_tree("void foo(){ bad( ; }")["errors"]

loop = """while (true) {
Wait(1.0,c_timeGame);
IntLoopBegin(1,4);
for (; !IntLoopDone(); IntLoopStep()) {
crew[IntLoopCurrentDeprecated()] = UnitLastCreated();
}
IntLoopEnd();
Wait(2.0,c_timeGame);
Use(crew[4]);
Wait(3.0,c_timeGame);
}"""
def needed(source):
    by_line = {}
    live_after_wait(source,by_line)
    return sorted(line for line,names in by_line.items() if "crew" in names)
assert needed(loop) == [8]
for variant in ['crew[0]', 'crew[5]', 'crew[i]', 'crew']:
    assert needed(loop.replace("crew[4]",variant)) == [2,8,10]
for prefix in ['break; ', 'continue; ', 'Use(crew[1]); ', 'if (a) ']:
    assert needed(loop.replace('crew[IntLoop',prefix+'crew[IntLoop')) == [2,8,10]
print('PASS Recovery AST and conservative loop array overwrites')

import xml.etree.ElementTree as ET
from ums_scenario.compiler.custom import (editable_callbacks, bind_local_entries,
    install_lazy, sync_callbacks, lazy_callbacks)
from ums_scenario.waits import helper_graph, wait_worker

lazy = """
trigger pending = null;
int playerId;
void blink(int p) {
    playerId = p;
    if (pending == null) { pending = TriggerCreate("onBlink"); }
    TriggerExecute(pending, false, false);
}
bool onBlink(bool testConds, bool runActions) {
    int p = playerId;
    const int limit = 13;
    int i;
    for (i = 1; i <= limit; i += 1) {
        Change(p);
        Wait(1.0, c_timeGame);
        Reset(p);
        Wait(1.0, c_timeGame);
    }
    Wait(0.3,c_timeGame);
    return true;
}
"""
entries = list(custom_entries(lazy, {"onBlink"}))
files, mirrors = editable_callbacks(ET.Element("TriggerData"), lazy, {}, entries)
workers = {}
bound, report = bind_local_entries(files,entries,helper_graph(""),workers,17,lazy,False)
assert bound == {"onBlink":[(17,"pending")]}, report
assert workers[17][2] == 3 and workers[17][3]["int"] == 3
assert "return UMSW_Run17();" in sync_callbacks(lazy,{},files,mirrors,bound)
assert 'TriggerCreate("onBlink")' in install_lazy([],mirrors,bound)[0]
assert not lazy_callbacks(lazy+"void destroy(){TriggerDestroy(pending);}",{"onBlink"})
assert not lazy_callbacks(lazy.replace("false, false","true, false"),{"onBlink"})
print("PASS lazy eventless handler, saved argument, counter and three waits")

worker, count, fields = wait_worker("gt_Event", """// Actions
if (!runActions) { return true; }
PlayerGroupLoopBegin(PlayerGroupActive());
for (; !PlayerGroupLoopDone(); PlayerGroupLoopStep()) {
    Wait(1.0, c_timeGame);
    Action(PlayerGroupLoopCurrentDeprecated(), "PlayerGroupLoopCurrent()");
}
PlayerGroupLoopEnd();
return true;""", 1)
assert count == 1 and fields["playergroup"] == 1 and fields["int"] == 1
assert "PlayerGroupLoopDone()" not in worker and "PlayerGroupPlayer(" in worker
assert '"PlayerGroupLoopCurrent()"' in worker
print("PASS suspended player loop snapshots its group and cursor")

from ums_scenario.frontend.recovery_ast import analyze_project

sources = {
    "lib.galaxy": """struct Row { int score; }; Row[4] rows;
int score(int p){return rows[p].score;}
static int hidden;
""",
    "main.galaxy": """include "lib"
const string Callback = "onBlink";
trigger pending;
void Init(){pending = TriggerCreate(Callback);}
int sum(int p){
    int i;
    for(i=0;i<4;i+=1){
        if(p>0 && score(i)>0){continue;}
        if(i==2){break;}
        Wait(1.0,1);
    }
    return score(p);
}
"""
}
trees=analyze_project(sources)
assert not any(t["errors"] for t in trees.values())
main=trees["main.galaxy"]
assert not main["semantic"]["diagnostics"],main["semantic"]["diagnostics"]
assert any(ty=="1.0 [fixed]" for _,ty in main["semantic"]["types"])
assert any(r[1:]==["lib.galaxy",2,"score"] for r in main["semantic"]["references"])
assert any(r[1:]==["lib.galaxy",1,"score"] for r in trees["lib.galaxy"]["semantic"]["references"])
assert list(custom_entries(sources["main.galaxy"],{"onBlink"}))==[("pending","onBlink",4)]
assert not list(custom_entries(sources["main.galaxy"].replace("const string","string"),{"onBlink"}))
edges=main["flow"]["edges"]
assert {"continue","step","break","init","true","false","return"} <= {k for a,b,k in edges}
assert all(0<=a<len(main["nodes"]) and -1<=b<len(main["nodes"]) for a,b,k in edges)
assert next(b for a,b,k in edges if k=="continue")==next(a for a,b,k in edges if k=="step")
assert next(b for a,b,k in edges if k=="break")==next(a for a,b,k in edges if k=="return")
for body,msg in [("Wait(1.0);","Expected 2"),("hidden = 1;","Undeclared symbol")]:
    t=analyze_project({**sources,"bad.galaxy":"void f(){"+body+"}"})["bad.galaxy"]
    if "hidden" in body:
        assert "hidden" in dict(t["semantic"]["unresolved"])
    else:
        assert any(msg in d[2] for d in t["semantic"]["diagnostics"]), t
print("PASS cross-file symbols, private declarations, const callbacks, SDK types and control-flow edges")
assert parse_tree('/* include "ignored" */ include "Lib" include "Extra"')["includes"]==["Lib","Extra"]
masked = '/* 😀 */ void f(){Log("/*");}'
t = parse_tree(masked,True)
assert not t['errors'] and masked[t['calls'][0][0]:].startswith('Log("/*")')
from tempfile import TemporaryDirectory
from pathlib import Path
from scenario_bind import local_sources
with TemporaryDirectory() as work:
    root = Path(work)
    (root/"MapScript.galaxy").write_text('/* include "ignored" */ include "A" include "B"')
    (root/"A.galaxy").write_text('include "B"')
    (root/"B.galaxy").write_text('include "A"')
    scripts,missing = local_sources(root)
    assert len(scripts)==3 and not missing

sdk = parse_tree("int[8] a; void f(){a[libNtve_gf_KillingPlayer()]+=1; Wait(1.0,c_timeGame);}", True)
assert not sdk["semantic"]["unresolved"] and not sdk["semantic"]["diagnostics"], sdk
assert sum(r[1]=="<catalog>" for r in sdk["semantic"]["references"])==3
liberty = "void f(){libLbty_InitLib();}"
assert parse_tree(liberty,True)["semantic"]["unresolved"]
assert not parse_tree('include "TriggerLibs/LibertyLib"\n'+liberty,True)["semantic"]["unresolved"]

# A broken mirror must not publish the preceding valid edit or a local include.
from pathlib import Path
root = ET.Element("TriggerData")
def callback_node(key, text):
    node = ET.SubElement(root, "Element", Type="CustomScript", Id=key)
    elem = ET.SubElement(node, "ScriptCode")
    elem.text = text
    return elem

a = callback_node("a", "bool First(bool c,bool r){ /* ☼ */ return true; }")
b = callback_node("b", "bool Second(bool c,bool r){return false;}")
original = (a.text, b.text)
export = "// 😀\n" + a.text.replace("/* ☼ */", "") + "\n" + b.text
entries = [("one", "First", 1), ("two", "Second", 2)]
local = {Path("helper.galaxy"): "void Old(){}"}
draft, mirrors = editable_callbacks(root, export, local, entries)
assert len(mirrors) == 2
draft[Path("helper.galaxy")] = "void New(){}"
draft[Path("Triggers/a.galaxy")] = a.text.replace("true", "false")
bound = {"First": [(21, "one")], "Second": [(22, "two")]}
for broken in ["", b.text.replace("bool c", "int c"), b.text + "\n" + b.text]:
    draft[Path("Triggers/b.galaxy")] = broken
    try:
        sync_callbacks(export, local, draft, mirrors, bound)
        raise AssertionError("invalid mirror survived")
    except ValueError as exc:
        assert "converted callback" in str(exc), exc
    assert (a.text, b.text) == original and local[Path("helper.galaxy")] == "void Old(){}"
draft[Path("Triggers/b.galaxy")] = b.text
updated = sync_callbacks(export, local, draft, mirrors, bound)
assert updated.count("return false;") == 2 and "☼" in updated and "☼" in a.text
assert local[Path("helper.galaxy")] == "void New(){}"
try:
    editable_callbacks(root, export + "\n" + original[1], {}, entries)
    raise AssertionError("duplicate export survived")
except ValueError as exc:
    assert "ambiguous exported callback" in str(exc), exc
print("PASS native XML callback ownership, Unicode offsets and atomic rejection of broken mirrors")
