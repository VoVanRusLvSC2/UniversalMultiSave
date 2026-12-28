"""Tree-local handle dimensions and escape boundaries."""
from unittest.mock import patch
from ums_scenario.analysis import widget_handles as handles

tree = {
    "intConstants": [["N", "4"]],
    "state": {
        "globals": [["panel", "Panel", [], None], ["other", "Panel", [], None],
                    ["rows", "int", ["N+1"], None], ["broken", "int", ["unknown"], None]],
        "records": [["Panel", [["button", "int", [], None], ["cells", "int", ["N+1", "N+1"], None],
                               ["blocked", "int", [], None], ["flags", "bool", [], None]]]],
    },
    "widgets": {"unsafeScalar": [], "invalidWrites": ["panel.blocked"]},
    "wholeRecords": ["other", "rows"],
}
keys = {"panel.button", "panel.cells[][]", "panel.blocked", "panel.flags", "other.button", "rows[]", "broken[]"}
with patch.object(handles, "extent", wraps=handles.extent) as resolve:
    sizes = handles.handle_dimensions(tree, keys)
    assert resolve.call_count == 2
assert sizes == {"panel.button": (), "panel.cells[][]": (5, 5), "rows[]": (5,), "broken[]": (0,)}
assert handles.map_records(tree, keys) == ["panel.button"]
assert handles.handle_dimensions(dict(tree, intConstants=[["N", "8"]]), keys)["rows[]"] == (9,)
assert handles.handle_dimensions(tree, keys) == sizes
print("PASS shared dimensions, isolated constants, escaped records and unknown bounds")
