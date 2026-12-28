"""The Rust scheduler must preserve the exact dependency and tie order."""
import random
from ums_scenario.analysis.ui_order import schedule
import ui_reference
from ui_reference import _reference, _reference_edge

rng = random.Random(1824)
for size in range(1, 60):
    fields = [f"field{i}" for i in range(size)]
    for _ in range(12):
        dependencies = []
        for i in range(1, size):
            if rng.randrange(3):
                dependencies.append((fields[i], tuple(rng.choices(fields[:i], k=rng.randrange(1,4)))))
        rng.shuffle(fields)
        for stable in (True, False):
            assert schedule(fields, dependencies, stable) == _reference(fields, dependencies, stable)
        fields.sort(key=lambda s: int(s[5:]))

for fields, deps in [
    (["a","b"], [("a",["b"]),("b",["a"])]),
    (["a","a"], [("a",["b"])]),
    (["a"], [("b",["a"])]),
]:
    for stable in (True, False):
        try:
            schedule(fields, deps, stable)
        except ValueError:
            continue
        raise AssertionError((fields, deps))
print("PASS stable parent, sibling and staged ordering, cycles and incomplete rosters")

from ums_scenario.analysis.ui_graph import resolve_edge

for parent in (1, 2, 5):
    for child in (1, 3, 5):
        for axis in ("0", "1", "5", "i0", "i1", "f()", "-1"):
            args = (f"panels[{axis}].dialog", "panels[i0].dialog",
                    [("i0", parent)], [("i0", str(child))])
            assert resolve_edge(*args) == _reference_edge(*args), args
print("PASS owner resolution across static cells and bounded loop axes")


from unittest.mock import patch
from ums_scenario.analysis import ui_graph


def graph_snapshot(rows, owners, excluded, links):
    report = []
    graph = ui_graph.build(rows, owners, set(owners), excluded, report)
    sites = [(ui_graph.shape(child),) for child in owners]
    graph.bind_layout({"relativeControls": links, "widgetOwners": sites})
    return graph.edges, graph.capacities, graph.windows, graph.anchors, report


for _ in range(250):
    rows = [("dialog[i0]", "Dialog", [("i0", 8)])]
    if rng.randrange(8) == 0:
        rows.append(("dialog[i1]", "Dialog", [("i1", 8)]))
    owners = {}
    links = []
    excluded = set()
    for i in range(12):
        child = f"item{i}[i0]"
        rows.append((child, "Control", [("i0", rng.randrange(1, 11))]))
        owners[child] = "dialog[" + rng.choice(["i0", "i0", "0", "1", "9", "i1"]) + "]"
        if rng.randrange(10) == 0:
            excluded.add(child)
        for j in range(rng.randrange(3)):
            links.append((i, f"item{rng.randrange(14)}[]"))
    actual = graph_snapshot(rows, owners, excluded, links)
    with patch.object(ui_graph, "core", ui_reference):
        expected = graph_snapshot(rows, owners, excluded, links)
    assert actual == expected
print("PASS ownership, incomplete anchors, ambiguous parents and cross-window cycles")
