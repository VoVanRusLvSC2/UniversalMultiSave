"""A diagnostic must never create a proof by matching English prose."""
from ums_scenario.compiler.ui_candidates import Candidate, Origin, slots, window
from ums_scenario.compiler.art_order import certify

diagnostic = str(window("panel"))
unproven = [diagnostic]
certify(unproven, ["panel"])
assert unproven == [diagnostic]

rows = [Candidate(Origin.BUILDER, "panel", "Local wording is irrelevant")]
certify(rows, ["panel"])
assert rows[0].startswith("Supported\tDialog\tpanel\t")
assert slots(rows, Origin.BUILDER) == {}

first = window("a")
second = window("b", isolated=True)
rows = ["Metadata", first, second]
assert slots(rows, Origin.ISOLATED) == {"b": 2}
rows.pop(0)
assert slots(rows, Origin.BUILDER) == {"a": 0}
rows.append(window("a", isolated=True))
assert slots(rows, Origin.BUILDER) == {}
assert slots(rows, Origin.ISOLATED) == {"b": 1}
print("PASS typed UI evidence, duplicate proofs, replacement and reindexing")
