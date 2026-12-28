"""Round-trip the Recovery declaration format and check the map metadata contract."""
from pathlib import Path
from tempfile import TemporaryDirectory
import json

from ums_scenario.frontend.storage import storage
from storage_reference import _reference_storage
from ums_scenario.native import core
from map_io.metadata import bank_names, player_slots
from metadata_reference import _reference_slots

code = "struct Record { int value; }; typedef Record Alias; Alias[3] gv_x;"
assert storage(code) == (("gv_x[i0].value", "int", (("i0", "3"),)),)

if core is not None:
    for size in (0, 1, None, 2**31 - 1, -3, 2**31):
        batch = [
            [["gv_x", "Alias", [3, size]], ["gv_y", "T", []]],
            [["T", [["member", "int", [1]], ["unitField", "unit", []]]]],
            [["Alias", "T", [4]]],
        ]
        rows = core.expand_fields(json.dumps(batch))
        actual = tuple((path, kind, tuple(axes)) for path, kind, axes in rows)
        assert actual == _reference_storage(*batch)
    try:
        core.expand_fields("[[]]")
    except ValueError:
        pass
    else:
        raise AssertionError("Corrupt declaration tree accepted")

demo = Path(__file__).resolve().parents[1] / "UniversalMultiSave_Test.SC2Map"
info = (demo / "MapInfo").read_bytes()
assert player_slots(demo) == _reference_slots(info) == (1, 2, 3, 4)
with TemporaryDirectory() as work:
    src = Path(work)
    (src / "MapInfo").write_bytes(info[:24])
    assert player_slots(src, [4, 2, 2]) == (2, 4)
    try:
        player_slots(src)
    except ValueError as exc:
        assert "--players" in str(exc)
    else:
        raise AssertionError("Truncated MapInfo accepted")

for name in ("Campaign", "First_01", "First0X01", "0_X_" * 12):
    base = "UMS12" + name.replace("0", "00").replace("_", "0X")
    assert bank_names(name) == tuple(
        base + side + str(part or "") for part in range(32) for side in "AB"
    )
for invalid in ("", "b.c", "x" * 49, "a/b"):
    try:
        bank_names(invalid)
    except ValueError:
        continue
    raise AssertionError(invalid)
