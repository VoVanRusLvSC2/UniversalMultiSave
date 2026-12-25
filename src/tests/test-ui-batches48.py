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

with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    manifest = root/"manifest.csv"
    report = root/"pair.tsv"
    def paired(route):
        report.write_bytes(("Partial\tDialog\tpanel[i0]\tExisting window\n"
                            "Partial\tControl\timg[i0]\tExisting control\n"+route).encode())
        manifest.write_text(header+f"A,pair.tsv,{hashlib.sha256(report.read_bytes()).hexdigest()},r1\n")
        return list(batches(inventory(manifest)))
    route="PlayerImage\tpanel[i0]\timg[i0]\tUMSW_Run2\tseat\t13"
    groups=paired(route)
    assert {g["kind"] for g in groups}=={"Dialog","Control"}
    assert all(tuple(g["field_routes"])==("PlayerImage",) for g in groups)
    try:
        paired(route.replace("13","0"))
    except ValueError:
        pass
    else:
        raise AssertionError("Invalid pair accepted")
print("PASS player image pairs occupy both UI routes and reject invalid capacity")
