"""Check the actual Recovery / native journal boundary, including scalar offsets."""
from ums_scenario.presentation import index_table_names, observe_actions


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
