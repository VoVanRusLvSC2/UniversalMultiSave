"""Check the actual Recovery / native journal boundary, including scalar offsets."""
import xml.etree.ElementTree as ET

from ums_scenario.presentation import gate_events, index_table_names, observe_actions, visual_bindings


def observe(text):
    recipes, counts, actors = {}, {}, {}
    script = observe_actions(text, recipes, counts, actors, vision=True)
    return script, recipes, counts, actors


prefix = '// Пример 🔧\r\n  '
for expr in ('Next()', 'UnitGetOwner(Next())', 'EventPlayer()+Advance()'):
    statement = f'TimerWindowDestroy(gv_slots[{expr}].window);'
    assert observe(prefix + statement) == (prefix + statement, {}, {}, {})

field = 'gv_slots[UnitGetOwner(UnitInventoryUnit(EventUnitInventoryItem()))].window'
result, recipes, counts, actors = observe(prefix + f'TimerWindowDestroy({field});')
assert result.startswith(prefix + 'if (')
assert f'{field}=0;' in result
assert counts == {'TimerWindowDestroy': 1} and not recipes and not actors

for text in (
    'TimerWindowDestroy /* retain */ (gv_window);',
    'ActorSend /* retain */ (gv_actor, "Destroy");',
    'string message = "TimerWindowDestroy(gv_window);";',
    'ActorSend(gv_actor, BuildMessage());',
):
    assert observe(text) == (text, {}, {}, {}), text

source = (
    'string UMSX_TableKey(string key) { return key; }\n'
    'DataTableSetInt(true, NextName(), 0);'
)
once = index_table_names(source)
assert once.count('UMSX_TableKey(NextName())') == 1
assert index_table_names(once) == once


# A collision in a library must not leave the map only partially rewritten.
def scope(parent, name):
    tree = ET.SubElement(parent, 'Root')
    ET.SubElement(tree, 'Item', Type='Trigger', Id='01')
    trigger = ET.SubElement(parent, 'Element', Type='Trigger', Id='01')
    ET.SubElement(trigger, 'Identifier').text = name
    ET.SubElement(trigger, 'Action', Type='FunctionCall', Id='02')


def handler(name):
    return f"""trigger {name};
bool {name}_Func(bool testConds, bool runActions) {{
    // Conditions
    if (testConds) {{ Check(); }}
    // Actions
    if (!runActions) {{ return true; }}
    Start();
    return true;
}}
"""


root = ET.Element('TriggerData')
scope(root, 'First')
lib = ET.SubElement(root, 'Library', Id='ZZ')
scope(lib, 'Second')
collision = ET.SubElement(lib, 'Element', Type='FunctionCall', Id='AB250000')
code = '// Первая 🛠\n' + handler('gt_First') + handler('libZZ_gt_Second')
before = ET.tostring(root)
try:
    gate_events(root, code)
except ValueError as exc:
    assert 'collision' in str(exc)
else:
    raise AssertionError('The library collision was ignored')
assert ET.tostring(root) == before
lib.remove(collision)
fenced, count = gate_events(root, code)
assert count == 2 and fenced.count('UMSX_Held()') == 2
assert lib.find("Element/Action").get("Library") == "ZZ"
before = ET.tostring(root)
assert gate_events(root, fenced) == (fenced, 0)
assert ET.tostring(root) == before

# A potential suspension in another action must not silence timer capture.
for join in ('TriggerExecute(other, true, true)', 'TriggerWaitForTrigger(other, true)'):
    root = ET.Element('TriggerData')
    scope(root, 'Flow')
    flow = handler('gt_Flow').replace(
        'Start();', join + ';\n    TimerStart(gv_t, 1.0, false, c_timeGame);'
    )
    patched, workers, _, report = visual_bindings(root, flow, '', False)
    assert (patched + workers).count('UMSX_Start(') == 1
    assert (patched + workers).count(join) == 1
    assert 'Observed\t1\tTimerStart' in report

# A late visual action collision cannot detach an earlier GUI action.
root = ET.Element("TriggerData")
scope(root, "First")
ET.SubElement(root.find("Root"), "Item", Type="Trigger", Id="03")
second = ET.SubElement(root, "Element", Type="Trigger", Id="03")
ET.SubElement(second, "Identifier").text = "Second"
ET.SubElement(second, "Action", Type="FunctionCall", Id="04")
collision = ET.SubElement(root, "Element", Type="FunctionCall", Id="AB230001")
code = (handler("gt_First") + handler("gt_Second")).replace(
    "Start();", "TimerStart(gv_t, 0.25, false, c_timeGame);"
)
before = ET.tostring(root)
try:
    visual_bindings(root, code, "", False)
except ValueError as exc:
    assert "collision" in str(exc)
else:
    raise AssertionError("The visual action collision was ignored")
assert ET.tostring(root) == before
root.remove(collision)
patched, workers, _, report = visual_bindings(root, code, "", False)
assert workers.count("UMSX_Start(") == 2 and "Observed\t2\tTimerStart" in report
assert patched.count("UMSX_Action") == 2
