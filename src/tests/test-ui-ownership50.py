"""Check alias invalidation, typed report ownership and paired UI witnesses."""
from ums_scenario.compiler.control_copies import filter_families
from ums_scenario.compiler.ui_candidates import slots, window, Origin
from ums_scenario.verification.ui_contracts import describe_widgets, describe_player_images


for reverse in (False, True):
    pairs = [("ghost", "icon"), ("copy", "icon"), ("other_copy", "label")]
    copies = dict(reversed(pairs) if reverse else pairs)
    rows = [(path, "Control", []) for path in [*copies, "icon", "label"]]
    parents = {"panel": ["icon"], "other": ["label"]}
    filter_families(copies, rows, parents, {"icon": ("panel",), "label": ("other",)},
                    {"ghost"}, {}, {"icon", "label"})
    assert copies == {"other_copy": "label"}
    assert parents == {"other": ["label"]}

first, second = window("z"), window("a")
rows = [first, "Partial\tDialog\tpanel\tExisting window", second]
describe_widgets(rows, children={"x": ("different",)}, builders=set(), eligible=set(),
                 shared_recipes={}, private={"panel"}, flag_panels={"panel": ["x"]},
                 staged={}, verified_controls={"x": ("label", 1)})
assert rows[1].startswith("Partial\tDialog\t")
assert rows[0] is first and rows[2] is second
assert list(slots(rows, Origin.BUILDER).items()) == [("z", 0), ("a", 2)]

rows.append("Partial\tControl\tx\tExisting control")
describe_player_images(rows, {"panel": ("x", ())}, {"panel": ["DialogControlFadeTransparency"]})
assert rows[1].startswith("Supported\tDialog\tpanel\t") and rows[3].startswith("Supported\tControl\tx\t")
assert rows[-1].startswith("Estimated\tControl.Fade\tx\t")
assert rows[0] is first and rows[2] is second
print("PASS order-independent private families, typed evidence and atomic player images")
