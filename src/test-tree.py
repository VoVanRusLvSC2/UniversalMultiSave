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
from ums_scenario.waits import wait_worker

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
bound, report = bind_local_entries(files,entries,{},workers,17,lazy,False,None,wait_worker)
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
