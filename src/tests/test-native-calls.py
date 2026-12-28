"""Check native source positions and UMS12 key compatibility independently."""
from hashlib import sha256
from ums_scenario.frontend.calls import calls, _reference_calls
from ums_scenario.keys import binding_key, fingerprint

for text in (
    'void f(){Outer("()",Inner(1, g[2]), {});}',
    '/* ignore( */\nDataTableSetString(true, key(1,2), "...,");',
    'run(\n /* a */ dict[x(1 /*,*/, 2)], "a,b", \n//,\n b\n);',
    'F(,a,,);',
    '// \U0001f600\nF("\u03bb", \u041f\u0440\u0438\u0432\u0435\u0442(1));',
    '',
):
    for prefix in (None, '', 'DataTable', 'F', 'Missing'):
        actual = list(calls(text, prefix=prefix))
        expected = list(_reference_calls(text, prefix=prefix))
        assert actual == expected
        assert [x.spans for x in actual] == [x.spans for x in expected]
    assert fingerprint(text) == sha256(text.encode()).hexdigest()[:16]
    for kind in ('Dialog', 'Control', 'unit', ''):
        assert binding_key(text, kind) == "A" + sha256((text + kind).encode()).hexdigest()[:16]

for text in ('ok();\n bad([)]', 'ok();\n ( /*', 'ok();\n}'):
    errors = []
    for parse in (calls, _reference_calls):
        try:
            next(parse(text))
        except ValueError as error:
            errors.append(str(error))
    assert len(errors) == 2 and errors[0] == errors[1]
