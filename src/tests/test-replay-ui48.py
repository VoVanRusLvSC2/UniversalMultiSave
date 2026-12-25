"""Replay must fail visibly on stale evidence and continue after a bad archive."""
import hashlib
from pathlib import Path
import sys
import tempfile

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from replay_ui import replay, select

groups = [{"field_routes":[], "cell_routes":[["ChildRebind"]], "fields":1, "maps":{"A":1,"B":1}},
          {"field_routes":["LiveControl48"], "cell_routes":[], "fields":1, "maps":{"B":1}}]
assert select(groups, {"ChildRebind","LiveControl48"}) == ["B"]
try:
    select(groups, {"typo"})
except ValueError:
    pass
else:
    raise AssertionError("Unknown selection silently skipped")
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    report = root/"a.tsv"
    report.write_bytes(b"Partial\tControl\tbutton\tExisting control\n")
    digest = hashlib.sha256(report.read_bytes()).hexdigest()
    manifest = root/"manifest.csv"
    manifest.write_text("map,report,sha256,revision\n" +
                        "".join(f"{n},a.tsv,{digest},r1\n" for n in "AB"))
    (root/"B_UMS.SC2Map").write_bytes(b"test")
    def inspect(archive, path):
        assert path==report and archive.name=="B_UMS.SC2Map"
        return {"Partial":1}
    a,b = replay(manifest,root,set(),inspect)
    assert "FileNotFoundError" in a["error"] and b["checks"]=={"Partial":1}
    report.write_bytes(b"")
    try:
        list(replay(manifest,root,set(),inspect))
    except ValueError as exc:
        assert "digest mismatch" in str(exc)
    else:
        raise AssertionError("Stale report")
print("PASS UI replay selection, archive failure isolation and report digest")
