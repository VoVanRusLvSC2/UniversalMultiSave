"""The editor prefixes GUI variables before compiling embedded Galaxy."""
from ums_scenario.semantics.bridge import verify_adapter_globals

names = {"ums_reg", "ums_armed"}
verify_adapter_globals(
    'while (j<libA55E0401_gv_ums_reg) { /* ums_reg */ Debug("ums_armed"); j+=1; }', names)
for expression in ["ums_reg", "libA55E0401_gv_ums_missing"]:
    try:
        verify_adapter_globals("int j=0;\nwhile (j<"+expression+") {j+=1;}",names)
    except ValueError as exc:
        assert "line 2" in str(exc) and expression in str(exc)
    else:
        raise AssertionError(expression)
print("PASS raw adapter rejects bare or nonexistent editor globals outside comments and strings")
