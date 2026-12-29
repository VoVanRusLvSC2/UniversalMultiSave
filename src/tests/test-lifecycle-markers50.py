"""Author literals must survive both adapter assembly and deferred hooks."""
from ums_scenario.fields import generate
from ums_scenario.templates import Lifecycle
from ums_scenario.frontend.recovery_ast import verify_worker

prefix = "@FIELDS $capture $install UMS_OnLoaded("
script = '''
int gv_score;
void Update(int p) {
    DataTableSetInt(true, "%s"+IntToString(p), gv_score);
}
''' % prefix
life = Lifecycle()
adapter, report = generate(script, [], [], expanded=True, lifecycle=life)
assert "TableFamilies\t1\t" in report
assert prefix in adapter
assert 'UMSX_Bind(16,TriggerCreate("UMS_AutoCapture"));' in adapter
assert 'UMSX_Bind(19,TriggerCreate("UMS_AutoApply"));' in adapter
packed = life.render(adapter)
assert packed.count(prefix) == 1
assert '"UMS.FieldReport","Fields   ' in packed
verify_worker(packed)

# A duplicate or missing real slot must still stop the build.
for broken in (adapter + "\n$install\n", adapter.replace("\n$capture\n", "\n")):
    try:
        life.render(broken)
    except ValueError as exc:
        assert "lifecycle slot" in str(exc)
    else:
        raise AssertionError("Invalid callback template accepted")
print("PASS lifecycle, field summary and event markers leave authored table keys untouched")
