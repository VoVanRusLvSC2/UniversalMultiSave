"""Exercise AST coordinates across the QuickJS and Rust boundary."""
from ums_scenario.frontend.recovery_ast import (
    action_statements, call_sites, entry_span, parse_tree, trigger_sites,
)


def test_positions():
    prefix = '// 🦀🐾\n/* 😀 */\n'
    actions = 'Print("😄"); Wait(0.0, c_timeGame);'
    function = prefix + 'void InitMap(){' + actions + '} // }'
    start, body, stop = entry_span(function)
    assert function[start:body].strip() == 'void InitMap(){'
    assert function[body:stop] == actions
    for source in (function, function.replace("😄", "Ж")):
        [(a, b, name)] = call_sites(source, ["Wait"])
        assert name == "Wait" and source[a:b].strip() == "Wait"
        tree = parse_tree(source)
        assert any(source[first:last].lstrip().startswith("Wait(") for first, last, *_ in tree["calls"])
    statements = action_statements(prefix + actions)
    assert any((prefix + actions)[a:b].strip().startswith("Wait(") for a, b, _ in statements)
    code = prefix + 'void Init(){trigger t=TriggerCreate("😀"); TriggerDestroy(t);}'
    sites, _ = trigger_sites(code)
    assert len(sites) == 2 and all(code.startswith(name, at) for at, name, _ in sites)
    print("PASS Recovery scalar spans across block comments, strings and adjacent astral characters")


if __name__ == "__main__":
    test_positions()
