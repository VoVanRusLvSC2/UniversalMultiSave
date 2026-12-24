"""Static evidence must survive map renames, deleted fields and mixed runs."""
from pathlib import Path
import hashlib
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2]/"tools"))
from compare_scenario_reports import compare, read_manifest


def reject(fn):
    try:
        fn()
    except ValueError:
        return
    raise AssertionError("invalid evidence accepted")


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    manifest = root/"test.csv"
    report = root/"report.tsv"

    def snapshot(payload):
        raw = payload.encode("utf8")
        report.write_bytes(raw)
        digest = hashlib.sha256(raw).hexdigest()
        manifest.write_text(f"map,revision,report,sha256\nHUD,build1,report.tsv,{digest}\n", encoding="utf8")
        return read_manifest(manifest)

    old = snapshot("Partial\tDialog\tx\told\nPartial\tControl\tx\told")
    new = snapshot("Supported\tDialog\tx\tnew\nPartial\tControl\ty\tadded")
    result = compare(old, new)
    assert result["maps"]["HUD"]["missing"] == result["maps"]["HUD"]["added"] == 1
    assert {item["after"] for item in result["changes"]} == {"Supported", "Partial", "Absent"}
    report.write_bytes(b"changed")
    reject(lambda: read_manifest(manifest))
    reject(lambda: snapshot("Partial\tDialog\tx\nSupported\tDialog\tx"))
    reject(lambda: compare(old, {}))
    reject(lambda: compare({**old,"extra":old["HUD"]}, {**new,"extra":("other","",{})}))
print("PASS static comparison separates disappeared fields, additions and support transitions")
