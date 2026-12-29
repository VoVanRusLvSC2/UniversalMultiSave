"""Cross the native boundary with actual records from both UI emitters."""
from hashlib import sha256
from ums_scenario.analysis.layer_rows import LayerSlots
from ums_scenario.compiler.selections import Selection
from ums_scenario.native import core


def expected(layout):
    return sha256(repr(layout).encode()).hexdigest()[:16]


rows = [("gv_警報[i0]", "Control", [("i0", "16")])]
pins = {"b": 0, "a": 1}
owners = {"'a": "x\n", "a": "\u2028"}
missing = {"c", "a"}
layers = LayerSlots((1, 0), (0, 1))
selection = Selection("item", (1,), None, native="private")
for expanded in (False, True):
    result = core.FieldSchema(expanded, pins, owners, missing)
    ref = (rows, sorted(pins.items()), sorted(owners.items()), sorted(missing)) if expanded else rows
    for part in [
        ("layout-groups50", (("host", layers),)),
        ("selection-peers48", [("item", selection)]),
        ("flag",),
        ("ordered", {"b": False, "a": 0}, ""),
    ]:
        assert core.field_signature(result, rows) == expected(ref)
        ref = (ref, *part)
        result = (result, *part)
    assert core.field_signature(result, rows) == expected(ref)
    assert core.field_signature(result, rows) == expected(ref)  # Reading does not append twice.

# Resolution can change an integer to a control and add a parent after
# the first tag. The schema must see both changes.
root = core.FieldSchema(False, {}, {}, set())
inventory = [("selected", "int", [])]
layout = (root, "shared-ui47", [])
before = core.field_signature(layout, inventory)
inventory[0] = ("selected", "Control", [])
inventory.append(("parent", "Dialog", []))
assert before != core.field_signature(layout, inventory)
assert core.field_signature(layout, inventory) == expected((inventory, "shared-ui47", []))

# A cyclic or unknown object must not silently acquire a transient address in its key.
cycle = []
cycle.append(cycle)
for item in (object(), cycle):
    try:
        core.field_signature((result, "invalid", item), rows)
    except ValueError:
        pass
    else:
        raise AssertionError("Invalid layout accepted")
