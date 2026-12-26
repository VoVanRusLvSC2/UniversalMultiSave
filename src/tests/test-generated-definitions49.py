"""Prevent separate Galaxy modules from exporting the same function body."""
from ums_scenario.frontend.recovery_ast import check_binding_order
from ums_scenario.templates import galaxy

a=galaxy("WindowGraph49")
b=galaxy("WindowRecord49")
assert "UMSF49_TimerWindowRecord" in b
check_binding_order({"a":a,"b":b})
check_binding_order({"headers":"bool UMS49_Test();", "map":"bool UMS49_Test(){return true;}"})
for files in [
    {"a":a,"b":b.replace("TimerWindowRecord","WindowRecord")},
    {"map":"void UMSX_Test(){}\nvoid UMSX_Test(){}"},
]:
    try:
        check_binding_order(files)
    except ValueError as exc:
        assert "duplicate function" in str(exc), exc
    else:
        raise AssertionError("Conflicting UMS functions accepted")
