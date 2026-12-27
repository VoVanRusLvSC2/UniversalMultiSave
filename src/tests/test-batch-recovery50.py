"""Only a complete set of independently verified archives gets a manifest."""
from hashlib import sha256
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
import batch_recovery as runner


def fake(job, root, cache):
    _, key, ident = job
    report = root / (key+".tsv")
    report.write_text("Supported\tint\tgv_score\tSaved\n",encoding="utf-8")
    return key, report.name, sha256(report.read_bytes()).hexdigest()


with TemporaryDirectory() as work:
    root = Path(work)
    inputs = [root/"One.SC2Map",root/"Two.SC2Map"]
    for path in inputs:
        path.touch()
    jobs = runner.plan(inputs,"QA")
    assert jobs==runner.plan(inputs[::-1],"QA")[::-1]
    assert jobs[0][2]!=jobs[1][2]
    with patch.object(runner,"run",side_effect=fake):
        runner.batch(inputs,root/"Good",root/"Cache")
        assert (root/"Good"/"manifest.csv").is_file()
        for sources, out in ((inputs,root/"Good"),(inputs*2,root/"Duplicate"),(inputs,inputs[0]/"Bad")):
            try:
                runner.batch(sources,out,root/"Cache")
            except (FileExistsError,ValueError):
                continue
            raise AssertionError(out)
    with patch.object(runner,"run",side_effect=ValueError("broken archive")):
        try:
            runner.batch(inputs,root/"Failed",root/"Cache")
        except RuntimeError as err:
            assert "broken archive" in str(err)
        else:
            raise AssertionError("incomplete set accepted")
    assert not (root/"Failed"/"manifest.csv").exists()
print("PASS stable QA identifiers, input isolation and failure-safe manifest")
