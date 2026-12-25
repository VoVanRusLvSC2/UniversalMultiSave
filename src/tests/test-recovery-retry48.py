"""An exhausted Recovery worker must not suppress a lifetime query."""
from unittest.mock import patch, Mock
import quickjs

from ums_scenario.frontend import recovery_ast as recovery

source = "void Drop(int id){DialogControlDestroy(id);}"
expected = recovery.dialog_retirements(source)
assert expected["script"]
for error in ("null", "InternalError: out of memory", "InternalError: interrupted"):
    stale = Mock()
    stale.get.return_value.side_effect = quickjs.JSException(error)
    with patch.object(recovery, "_worker_parser", return_value=(stale, None)) as cached:
        assert recovery.dialog_retirements(source) == expected
        cached.cache_clear.assert_called_once()

vm = Mock()
vm.get.return_value.return_value = None
with patch.object(recovery, "_worker_parser", return_value=(vm,None)), patch.object(recovery, "_vm") as new:
    assert recovery.dialog_retirements(source)["all_controls"]
    vm.get.return_value.side_effect = quickjs.JSException("ReferenceError: missing")
    try:
        recovery.dialog_retirements(source)
    except quickjs.JSException as exc:
        assert "ReferenceError" in str(exc)
    else:
        raise AssertionError("query error swallowed")
    new.assert_not_called()
print("PASS resource exception gets one isolated Recovery query, syntax and unrelated failures preserved")
