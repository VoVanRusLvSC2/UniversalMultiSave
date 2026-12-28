"""Independent UMS12 wire-format check against the original ordered repr."""
from hashlib import sha256
from itertools import product

from ums_scenario.compiler.frames import wait_schema, wait_schemas


def reference(workers, joins, doodads):
    prefix = ""
    if any(set(data[3]) & {"unitgroup", "playergroup"} for data in workers.values()):
        prefix = "groups2:"
    if any(data[3].get("doodad") for data in workers.values()):
        prefix += f"doodad47:{tuple(doodads)!r}:"
    key = sha256((prefix + repr(workers)).encode()).hexdigest()[:16]
    if joins:
        key = sha256(f"join2:{key}".encode()).hexdigest()[:16]
    return key


body = "        lv_a[0]=uwDataunit1[uwSlot];\n"
clear = "    uwDataunit1[uwSlot]=null;\n"
spill = "    uwDataunit1[uwSlot]=lv_a[0];\n"
loop = "    uwLoop[uwSlot]=IntLoopCurrent(); // cursor 6\n"
loop += "    if (uwPc>0) { IntLoopBegin(uwLoop[uwSlot],-1); } // cursor resume\n"
labels = ("", "éβ", "it's", 'a"b', "мир\n", "a\\b", "\0\u00a0🚀\u200b", "'\"")
trials = 0
for joins, ids, group, placed, text in product(
    (True, False), ([], [14], [21, 14]), ("unitgroup", "playergroup", "int"), (True, False), labels
):
    widths = {group: 1, "unit": 1}
    if placed:
        widths["doodad"] = 1

    def layout(tail):
        return {9: ("gt_Test", body + tail, 6, widths), 2: ("gt_X", text, 1, {})}

    current = layout(clear + loop)
    expected = [reference(layout(tail), joins, ids)
                for tail in (clear + loop, spill + loop, clear, spill)]
    assert wait_schema(current, joins, ids) == expected[0]
    assert wait_schemas(current, joins, ids) == expected
    trials += 1
assert wait_schemas({}, False) == [reference({}, False, ())]
print("PASS", trials, "ordered UMS12 signatures, legacy spills, cursors and Unicode")
