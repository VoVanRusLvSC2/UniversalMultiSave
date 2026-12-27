"""Literal cell evidence never promotes siblings or crosses maps."""
import hashlib
from pathlib import Path
import sys
import tempfile
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from ui_batches import inventory, batches, regression_order, plan, first_wave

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

# Identical routes can lack different ownership facts. The first map that
# covers a route does not cover its siblings on maps with different ASTs.
with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    manifest = root/"manifest.csv"
    records = []
    for name, stage in (("A","escapes"), ("B","escapes"), ("C","untyped-site"),
                        ("D","no-publication"), ("E",None)):
        body = "Partial\tControl\titems[i0]\tExisting control\n"
        if stage:
            body += 'ObjectEvidence50\tControl\titems[i0]\t{"stage":"'+stage+'"}\n'
        report = root/(name+".tsv")
        report.write_bytes(body.encode())
        records.append(f"{name},{report.name},{hashlib.sha256(report.read_bytes()).hexdigest()},r1\n")
    for order in (records, list(reversed(records))):
        manifest.write_text(header+"".join(order))
        result = plan(manifest)
        assert result["partial_ui"] == 5 and len(result["groups"]) == 1
        assert result["first_batch"] == {"maps":["A","C","D"],"fields_on_maps":3,
                                         "groups_represented":3,"groups_total":4}
        assert sum(row["fields"] for row in result["stages"]) == 5
        assert result["stages"][0]["fields"] == 2
        assert result["stages"][0]["first_batch"]["fields_on_maps"] == 1
        assert {s["stage"] for s in result["stages"]} == {
            "escapes","untyped-site","no-publication","unreported"}
print("PASS AST stages split identical routes without counting unsampled fields")

# Preserve legacy route ordering. A targeted run picks the denser map.
tied = [{"maps": {"Small": 1, "Wide": 12}, "fields": 13}]
assert list(regression_order(tied)) == ["Small"]
assert first_wave(tied)["maps"] == ["Wide"]
assert first_wave(tied)["fields_on_maps"] == 12
assert first_wave([])["maps"] == []

from ui_batches import investigation_keys

def sample(field, calls):
    return {"map":"A", "field":field, "stage":"no-publication",
            "evidence":{"unclaimed_reads":[{"previous":c,"before_wait":""} for c in calls]}}

investigations = list(investigation_keys([
    {"kind":"Control", "items":[sample("a",["Build","Build"]),sample("b",["Build","Other"])]},
    {"kind":"Control", "items":[sample("c",["Build"])]},
    {"kind":"Dialog", "items":[sample("d",["Build"])]}
]))
assert [row["fields"] for row in investigations]==[2,1,1]
assert investigations[0]["routes"]==[0,1] and investigations[0]["members"]==[["A","a"],["A","c"]]
print("PASS shared reasons cross routes but do not merge control roles or mixed origins")
