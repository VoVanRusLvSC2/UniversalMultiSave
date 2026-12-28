"""Exercise the same four phases and bank preflight with colliding map roots."""
import xml.etree.ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.native import core


for name in ("k", "mask", "i0", "scanCost"):
    source = f"region {name}; void InitMap(){{{name}=RegionFromId(23);}}"
    state = scan_scripts(ET.fromstring("<TriggerData/>"), source, {})
    # Model a field declared in an imported script block. The set of allowed
    # targets is already provided by the reference analysis at this boundary.
    state.add_storage([("region", name, [], "")])
    state.static_refs[name] = (23, 42)
    code, report = generate(source, [], [], expanded=True, scripts=state)
    assert "@global@" not in code, name
    assert f"{name}=RegionFromId(42)" in code
    assert f"Invalid region target {name}" in code
    if name in ("k", "mask"):
        guard = code.split("bool UMS_AutoCheckFields(", 1)[1].split("\n}", 1)[0]
        assert f"umsLocal_{name}" in guard, guard

labels = core.field_labels(["k", "i0"], "int umsLocal_k;")
body = 'k="i0; k @global@k"; @global@k[i0].k = 7;'
assert core.rename_fields([body], labels) == [
    'umsLocal_k_="i0; k @global@k"; k[umsLocal_i0].k = 7;'
]
print("PASS global collision in reference, diagnostic, alias check and literal text")
