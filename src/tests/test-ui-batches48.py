"""Literal cell evidence never promotes siblings or crosses maps."""
import hashlib
from pathlib import Path
import sys
import tempfile
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from ui_batches import inventory, batches, regression_order

with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    manifest = root/"manifest.csv"
    header = "map,report,sha256,revision\n"
    rows = []
    for name in ("One","Two","Three"):
        content = ("Partial\tControl\tbuttons[i0]\tExisting control\n"
                   "Supported\tControl\tbuttons[4]\tKnown\n"
                   "OwnedPosition\tControl\tbuttons[4]\n"
                   "Partial\tDialog\tmenu\tExisting window\n")
        if name != "Three":
            content += ("ScalarWidgetFactory\tControl\tbuttons[1]\n"
                        "OwnedPosition\tControl\tbuttons[1]\n")
        report = root/(name+".tsv")
        report.write_bytes(content.encode())
        rows.append(f"{name},{report.name},{hashlib.sha256(report.read_bytes()).hexdigest()},r1\n")
    manifest.write_text(header+"".join(rows))
    groups = list(batches(inventory(manifest)))
    assert [g["fields"] for g in groups] == [3,2,1]
    assert list(regression_order(groups)) == ["One","Three"]
    assert groups[1]["items"][0]["cells"] == {"buttons[1]":["OwnedPosition","ScalarWidgetFactory"]}
    assert groups[2]["items"][0]["cells"] == {}
    manifest.write_text(header+"".join(rows).replace("r1","r2",1))
    try:
        inventory(manifest)
    except ValueError as exc:
        assert "Mixed" in str(exc)
    else:
        raise AssertionError("mixed revisions")
print("PASS UI batch inventory separates maps, cells, route families and build revisions")
