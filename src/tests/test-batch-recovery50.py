"""Only a complete set of independently verified archives gets a manifest."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_roundtrip import compare as compare_components
import batch_recovery as runner
import recheck_archives as recheck


def fake(job, root, cache):
    _, key, ident = job
    report = root / (key+".tsv")
    report.write_text("Supported\tint\tgv_score\tSaved\n",encoding="utf-8")
    archive = root / (key+".SC2Map")
    archive.write_bytes(ident.encode())
    return key, report.name, recheck.digest(report), archive.name, recheck.digest(archive), 60, 2, {}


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

    import json

    def incomplete(job, root, cache):
        if job[1] == "Two":
            raise ValueError("invalid Galaxy")
        return fake(job, root, cache)

    partial = root / "Partial"
    with patch.object(runner, "run", side_effect=incomplete):
        try:
            runner.batch(inputs, partial, root/"Cache")
        except recheck.BatchError as err:
            assert err.failed == ("Two",)
        else:
            raise AssertionError("subset published as a full run")
    assert not (partial / "manifest.csv").exists()
    assert json.loads((partial / "retry.json").read_text()) == [str(inputs[1].resolve())]
    subset = partial / "verified-subset.csv"
    assert [row[0] for row in recheck.pairs(subset)] == ["One"]
    try:
        recheck.baseline_reports(root / "Good" / "manifest.csv", ["One"])
    except ValueError:
        pass
    else:
        raise AssertionError("incomplete set accepted as the full baseline")
    damaged = root / "Damaged"
    damaged.mkdir()
    receipt = fake(jobs[0], damaged, root/"Cache")
    (damaged / receipt[3]).write_bytes(b"changed")
    try:
        runner.write_receipts(damaged, [receipt])
    except ValueError:
        pass
    else:
        raise AssertionError("changed archive included in subset")
    print("PASS failed batch preserves only verified receipts and the missing input list")

    manifest = root/"Good"/"manifest.csv"
    output = root/"verified.json"
    original = manifest.read_bytes()

    def rejects(exc, action):
        try:
            action()
        except exc:
            return
        raise AssertionError("invalid batch accepted")

    # Scheduling metadata is independent of evidence. A slow map can be
    # verified first while its previous report is still matched by name.
    baseline = manifest.parent / "previous.csv"
    baseline.write_text(manifest.read_text().replace(",60,2\n", ",90,3\n", 1), encoding="utf-8")
    visits = []
    def followup(job, folder, cache, previous):
        assert previous == (manifest.parent / (job[1]+".tsv")).resolve()
        visits.append(job[1])
        return fake(job, folder, cache)

    with patch.object(runner,"run",side_effect=followup):
        runner.batch(inputs[::-1],root/"Next",root/"Cache",jobs=1,baseline=baseline)
        assert visits == ["One","Two"]
        rejects(ValueError, lambda: runner.batch(inputs[:1],root/"Short",root/"Cache",baseline=baseline))
        assert not (root/"Short").exists()
    with patch.object(recheck,"verify",return_value={"Partial":0}) as verifier:
        run = recheck.batch(root/"Next"/"manifest.csv", root/"diff.json", baseline=baseline)
        assert run["comparison"]["One"]["missing"] == 0
        assert {call.kwargs["previous"] for call in verifier.call_args_list} == {
            (manifest.parent / (name+".tsv")).resolve() for name in visits}
        # Replace the field while keeping the same total. This must not
        # produce a green receipt even if the current archives are valid.
        candidate = root/"Next"/"manifest.csv"
        report = candidate.parent/"Two.tsv"
        old = recheck.digest(report)
        report.write_text("Supported\tint\tgv_other\tSaved\n")
        candidate.write_text(candidate.read_text().replace(old,recheck.digest(report)))
        rejects(ValueError, lambda: recheck.batch(candidate,root/"lost.json",baseline=baseline))
        assert not (root/"lost.json").exists()
    print("PASS baseline map identity, longest-first scheduling and equal-count field loss")

    with patch.object(runner,"run",side_effect=AssertionError("unexpected rebuild")), \
            patch.object(recheck,"verify",return_value={"Partial": 2}) as probe:
        results = recheck.batch(manifest,output,2)
        assert [row["map"] for row in results["maps"]] == ["One","Two"]
        assert probe.call_count == 2 and output.is_file()
        assert manifest.read_bytes() == original
        rejects(FileExistsError, lambda: recheck.batch(manifest,output))
        bad = root/"bad.json"
        def check():
            recheck.batch(manifest,bad,2)
        for before, after in ((b"One,Good", b"One,Other"), (b"One,Good", b"Two,Good"),
                              (b"One.SC2Map", b"Two.SC2Map"), (b"archive_sha256", b"missing")):
            manifest.write_bytes(original.replace(before,after))
            rejects(ValueError, check)
        manifest.write_bytes(original)
        for path, error in ((root/"Good"/"One.SC2Map",RuntimeError),(root/"Good"/"One.tsv",ValueError)):
            data = path.read_bytes()
            path.write_bytes(data+b"!")
            rejects(error, check)
            path.write_bytes(data)
        def race(archive, report):
            archive.write_bytes(b"other")
            return {"Partial": 0}
        probe.side_effect = race
        try:
            check()
        except RuntimeError as err:
            assert "One " in str(err) and "Two " in str(err)
        else:
            raise AssertionError("archive changed inside the verifier")
        assert not bad.exists()
    print("PASS packed-only verification, tampering, duplicate keys, mixed revisions and no partial receipt")
print("PASS stable QA identifiers, input isolation and failure-safe manifest")

# MPQ may change ordering and name case. All component payloads, including
# non-script data, have to survive byte for byte.
with TemporaryDirectory() as work:
    source, clean = Path(work)/"source", Path(work)/"clean"
    for folder in (source, clean):
        folder.mkdir()
        (folder/"MapScript.galaxy").write_bytes(b"void InitMap(){}")
        (folder/"Triggers").write_bytes(b"<Triggers/>")
        (folder/"Base.SC2Data").mkdir()
    (source/"Base.SC2Data"/"data").write_bytes(b"original")
    restored = clean/"Base.SC2Data"/"DATA"
    restored.write_bytes(b"original")
    assert compare_components(source, clean) == {"components":3, "triggers":True, "script":True}
    for path in (restored, clean/"Triggers", clean/"MapScript.galaxy"):
        payload = path.read_bytes()
        path.write_bytes(payload+b"!")
        rejects(ValueError, lambda: compare_components(source,clean))
        path.unlink()
        rejects(ValueError, lambda: compare_components(source,clean))
        path.write_bytes(payload)
    (clean/"Extra").touch()
    rejects(ValueError, lambda: compare_components(source,clean))
print("PASS rollback export rejects changed, extra and missing components")


with TemporaryDirectory() as work:
    root = Path(work)
    source = root / "Original.SC2Map"
    source.write_bytes(b"untouched")
    executable = root / "Packaged wizard.exe"
    executable.touch()

    def prepare_packaged(argv, *, cwd, env, **kwargs):
        assert argv[:2] == [executable, "--prepare"]
        assert argv[2] == cwd / source.name
        assert cwd == root / "Output" / "Original"
        assert "PYTHONHOME" not in env and "PYTHONPATH" not in env
        assert argv[2].read_bytes() == b"untouched"
        local = Path(env["LOCALAPPDATA"])
        local.mkdir()
        (local / "report.tsv").write_text("Supported\tint\tgv_score\tSaved\n", encoding="utf-8")
        (cwd / "Original_UMS.SC2Map").write_bytes(b"packed")

    def verify_packaged(archive, report, env, previous):
        assert env["PYTHONPATH"] == "verifier"
        assert archive.read_bytes() == b"packed"
        assert report.name == "report.tsv"
        return {"Partial": 0}

    with patch.dict(runner.os.environ, {"PYTHONPATH": "verifier", "PYTHONHOME": "dev"}), \
         patch.object(runner.subprocess, "run", side_effect=prepare_packaged), \
         patch.object(runner, "verify", side_effect=verify_packaged):
        runner.batch([source], root / "Output", root / "Cache", executable=executable)
    assert source.read_bytes() == b"untouched"
    assert (root / "Output" / "manifest.csv").is_file()
print("PASS packaged wizard runs in isolation from the source verifier")
