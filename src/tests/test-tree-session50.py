"""Check isolation of the reused syntax session with result caching disabled."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from unittest.mock import patch

from ums_scenario.frontend.recovery_ast import _parser_input, _ranges, _vm, parse_tree


def fresh(source):
    text = _parser_input(source)
    raw = _vm().get("umsTree")(text, False)
    return _ranges(text, json.loads(raw))


with patch.dict(os.environ, UMS_AST_CACHE="off"):
    cases = [
        "", "void X( {", "void X() {}", 'string X = "/* literal */";',
        "/* comment */ int X;", "// \U0001F680\nvoid X(){Wait(1.0,0);}",
        *[f'void X(){{ trigger t = TriggerCreate("Handler{i}"); }}' for i in range(24)],
    ]
    baseline = [fresh(source) for source in cases]
    assert list(map(parse_tree, cases)) == baseline
    probe = _vm()
    probe.eval('umsTree = () => "{}"')
    assert probe.get("umsTree")(cases[-1], False) == "{}"
    assert list(map(parse_tree, reversed(cases))) == baseline[::-1]
    with ThreadPoolExecutor(4) as pool:
        assert list(pool.map(parse_tree, cases * 3)) == baseline * 3
