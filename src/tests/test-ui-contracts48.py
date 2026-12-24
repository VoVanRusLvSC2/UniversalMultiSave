"""An available constructor is insufficient evidence of private UI state."""
from ums_scenario.verification.ui_contracts import describe_layouts, describe_widgets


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
