"""An available constructor is insufficient evidence of private UI state."""
from ums_scenario.verification.ui_contracts import describe_layouts, describe_widgets, describe_live_controls


def classify(verified, shared=()):
    rows = ["Partial\tDialog\td\tExisting window",
            "Partial\tControl\ta\tExisting control",
            "Partial\tControl\tb\tExisting control",
            "Partial\tControl\tstock\tExisting control",
            "Unsupported\tControl\tb\tNo proof"]
    describe_layouts(rows, [("stock", ["one", "two"])])
    describe_widgets(rows, children={"a":("d",), "b":("d",)}, builders={"d"},
                     eligible={"d"}, shared_recipes=shared, private={"d"},
                     flag_panels={"d":["a","b"]}, staged={}, verified_controls=verified)
    assert rows[-1]=="Unsupported\tControl\tb\tNo proof"
    assert rows[3].startswith("Partial\tControl\tstock\tStock layout with 2 binding rules")
    return [entry.split("\t")[0] for entry in rows[:3]]


assert classify({"a":("label", 2)})==["Partial","Supported","Partial"]
both = {"a":("label", 2), "b":("button", 0)}
assert classify(both)==["Supported"]*3
assert classify(both, {"b"})==["Partial","Supported","Partial"]
assert classify(both, {"d"})==["Partial","Supported","Supported"]
print("PASS window support requires verified children and distinguishes shared and stock layouts")


rows = [f"Partial\tControl\t{path}\tExisting control" for path in "abcd"]
rows.append("Partial\tControl\te\tSpecific template limitation")
describe_live_controls(rows, dict.fromkeys("abce", "window"), {"a": "Button", "b": "Image"}, {"a": 5})
assert "5 assignments" in rows[0] and "Event bindings" in rows[0]
assert "Image under window" in rows[1] and "predecessors" not in rows[1]
assert "No independent control constructor" in rows[2]
assert rows[3].endswith("Existing control") and rows[4].endswith("Specific template limitation")
assert all(row.startswith("Partial\t") for row in rows)
print("PASS surviving handles, raw constructors and visible predecessors have distinct limits")
