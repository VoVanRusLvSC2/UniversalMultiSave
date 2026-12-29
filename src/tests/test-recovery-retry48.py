"""An exhausted Recovery worker must not suppress a lifetime query."""
from unittest.mock import patch, Mock
from ums_scenario.native import core

from ums_scenario.frontend import recovery_ast as recovery

source = "void Drop(int id){DialogControlDestroy(id);}"
expected = recovery.dialog_retirements(source)
assert expected["script"]
for error in ("null", "InternalError: out of memory", "InternalError: interrupted"):
    stale = Mock()
    stale.get.return_value.side_effect = core.RecoveryError(error)
    with patch.object(recovery, "_worker_parser", return_value=(stale, None)) as cached, \
            patch.object(recovery, "_worker_vm", wraps=recovery._worker_vm) as fresh:
        assert recovery.dialog_retirements(source) == expected
        cached.cache_clear.assert_called_once()
        fresh.assert_called_once_with(full=True)

vm = Mock()
vm.get.return_value.return_value = None
with patch.object(recovery, "_worker_parser", return_value=(vm,None)), patch.object(recovery, "_worker_vm") as new:
    assert recovery.dialog_retirements(source)["all_controls"]
    vm.get.return_value.side_effect = core.RecoveryError("ReferenceError: missing")
    try:
        recovery.dialog_retirements(source)
    except core.RecoveryError as exc:
        assert "ReferenceError" in str(exc)
    else:
        raise AssertionError("query error swallowed")
    new.assert_not_called()
# A second resource failure is surfaced, never retried in a loop.
stale = Mock()
stale.get.return_value.side_effect = core.RecoveryError("InternalError: interrupted")
with patch.object(recovery, "_worker_parser", return_value=(stale, None)), \
        patch.object(recovery, "_worker_vm", return_value=stale) as fresh:
    try:
        recovery.dialog_retirements(source)
    except core.RecoveryError as exc:
        assert "interrupted" in str(exc)
    else:
        raise AssertionError("second failure swallowed")
    fresh.assert_called_once_with(full=True)
    assert stale.get.return_value.call_count == 2

print("PASS resource exception gets one isolated Recovery query, syntax and unrelated failures preserved")
