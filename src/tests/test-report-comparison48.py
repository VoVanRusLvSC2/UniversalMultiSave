"""Static evidence must survive map renames, deleted fields and mixed runs."""
from pathlib import Path
import hashlib
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2]/"tools"))
from compare_scenario_reports import compare, compare_files, needs_review, read_manifest, review_counts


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

    from compare_scenario_reports import read_evidence
    window="Supported\tDialog\tgv_window\tchecked\n"
    pair = "ImagePair\tgv_window\tgv_icon\tExclusive factory\n"
    partners = window + "Partial\tControl\tgv_icon\tHistory missing\n"
    snapshot(partners + pair)
    bindings = read_evidence(manifest)[1]["HUD"]
    assert bindings["ImagePair","Control","gv_icon","gv_window"] == 1
    assert bindings["ImagePair","Dialog","gv_window","gv_icon"] == 1
    saved = root / "pairs.csv"
    saved.write_text(manifest.read_text().replace("report.tsv","pairs.tsv"))
    (root/"pairs.tsv").write_bytes(report.read_bytes())
    snapshot(partners)
    assert needs_review(compare_files(saved, manifest))
    reject(lambda: snapshot(partners + pair * 2))
    reject(lambda: snapshot(window + pair))
    reject(lambda: snapshot(partners + pair.replace("gv_icon", "gv_window")))
    graph = window + "WindowRoot49\tDialog\tgv_window\t1\nWindowEdge49\tControl\tgv_button\tgv_window\tgv_window\n"
    snapshot(graph)
    graph_manifest = root/"graph.csv"
    (root/"graph.tsv").write_bytes(report.read_bytes())
    graph_manifest.write_text(manifest.read_text().replace("report.tsv","graph.tsv"))
    extra = "WindowEdge49\tControl\tgv_child\tgv_window\tgv_window\n"
    reject(lambda: snapshot(graph + extra))
    reject(lambda: snapshot(graph.replace("\t1\n","\t2\n") + extra.replace("gv_child","gv_button")))
    reject(lambda: snapshot(graph + "WindowRoot49\tDialog\tgv_window\t1\n"))
    snapshot(graph.replace("\t1\n","\t2\n") + extra)
    assert not needs_review(compare_files(graph_manifest,manifest))
    for edit in (graph.replace("gv_button","gv_child"), graph.replace("gv_window\n","gv_window[0]\n")):
        snapshot(edit)
        assert needs_review(compare_files(graph_manifest,manifest))
    before = window + "DirectClaim48\tDialog\tgv_window\tclaim\nPartial\tControl\tc[i0]\tLive\nGuardedClaim48\tControl\tc[i0]\tgv_window\n"
    snapshot(before)
    (root/"guarded.tsv").write_bytes(report.read_bytes())
    prior = root/"guarded.csv"
    prior.write_text(manifest.read_text().replace("report.tsv","guarded.tsv"))
    layers = (window + "Supported\tControl\tc[i0]\tChecked\n"
        "WidgetPreflight\tControl\tc[i0]\tgv_window\nWidgetPreflight\tDialog\tgv_window\t-\n"
        "RegisteredControl49\tControl\tc[i0]\tgv_window\tc_triggerControlTypeButton\tclick\n"
        "RegisteredWindow49\tDialog\tgv_window\tvisible\n"
        "DirectClaim48\tControl\tc[i0]\tclaim\nScalarWidgetFactory\tDialog\tgv_window\tfactory\n"
        "LayerRow50\tControl\tc[i0]\tgv_window\t0\t5\t0:-\n")
    snapshot(layers)
    outcome = compare_files(prior, manifest)
    assert not needs_review(outcome) and outcome["maps"]["HUD"]["ui_migrated"] == 2
    assert sum(row["migrated_to"] == "LayerRow50" for row in outcome["ui_changes"]) == 2
    for line in layers.splitlines(True)[2:]:
        snapshot(layers.replace(line, ""))
        assert needs_review(compare_files(prior, manifest)), line
    for edit in (layers.replace("gv_window\t0","another\t0"),
                 layers.replace("Supported\tControl", "Partial\tControl"),
                 layers.replace("gv_window\tc_trigger", "another\tc_trigger")):
        snapshot(edit)
        assert needs_review(compare_files(prior, manifest))
    reject(lambda: snapshot(layers.replace("0:-", "0:-,0:-")))
    reject(lambda: snapshot(layers.replace("\t5\t0:-", "\t0\t0:-")))
    print("PASS guarded ownership upgrades require the same panel, generation claim and captured properties")

    snapshot(window)
    assert needs_review(compare_files(graph_manifest,manifest))
    print("PASS window growth retains every prior edge, owner and projection")

    family=window+"AtomicWindow50\tDialog\tgv_window\tgv_title,gv_button\tBuild\tBoot\tgt_Init\tInitMap\n"
    startup = window+"FixedBuilder50\tDialog\tgv_window\tgv_title,gv_button\n"
    shared = "Supported\tControl\tgv_choices[i0]\tchecked\nSharedList50\tControl\tgv_choices[i0]\tgv_window[i0]\tc_triggerControlTypePulldown\t31\n"
    snapshot(window + shared)
    reject(lambda: snapshot(window + shared.replace("\t31", "")))
    snapshot(startup)
    order = read_evidence(manifest)[1]
    snapshot(startup.replace("gv_title,gv_button", "gv_button,gv_title"))
    assert order!=read_evidence(manifest)[1]
    reject(lambda: snapshot(startup.replace("gv_title", "gv_button")))
    snapshot(family)
    before=read_evidence(manifest)[1]
    snapshot(family.replace("gv_title,gv_button","gv_button,gv_title"))
    assert before!=read_evidence(manifest)[1]
    reject(lambda: snapshot(family.replace("gv_title","gv_button")))
    reject(lambda: snapshot(family.replace("InitMap","Other")))
    reject(lambda: snapshot(window+"ImageWindow50\tDialog\tgv_win\tgv_image\n"))
    reject(lambda: snapshot(window+"SlotClick50\tControl\tgv_button\tClick\n"))
    print("PASS window family order and complete slot evidence tracked")

    base="Supported\tControl\tgv_button\ttracked\n"
    snapshot(base+"ExternalSkipped\tint\tlib_gv_label\tWindow can be destroyed\n")
    skipped=root/"skipped.csv"
    (root/"skipped.tsv").write_bytes(report.read_bytes())
    skipped.write_text(manifest.read_text().replace("report.tsv","skipped.tsv"))
    result=compare_files(skipped,manifest)
    assert not needs_review(result) and needs_review(result,require_full=True)
    snapshot(base)
    assert needs_review(compare_files(skipped,manifest))
    snapshot(base+"Supported\tControl\tlib_gv_label\tverified\n")
    assert not needs_review(compare_files(skipped,manifest),require_full=True)

    for witness in ("CursorStartup49\tControl\tx\tparent\tRead/1",
                    "CursorDependency49\tControl\tx\tRead/1\tLibrary\tUnitRemove",
                    "FixedWindow49\tDialog\tx\tCreate\tBoot\tHandle\tInstall\tInitMap"):
        base="Partial\t"+witness.split("\t")[1]+"\tx\ttracked\n"
        snapshot(base+witness)
        reject(lambda: snapshot(base+witness.rsplit("\t",1)[0]))

    for tag in ("CursorOwner49","StagedInheritance49","SharedRawButton49","SharedNativeLabel49","PrivateWindow49"):
        kind="Dialog" if tag=="PrivateWindow49" else "Control"
        base=f"Partial\t{kind}\tx\ttracked\n"
        witness=f"{tag}\t{kind}\tx\tparent"
        snapshot(base+witness)
        prior=root/"witness.csv"
        (root/"witness.tsv").write_bytes(report.read_bytes())
        prior.write_text(manifest.read_text().replace("report.tsv","witness.tsv"))
        snapshot(base)
        delta=compare_files(prior,manifest)
        assert delta["ui_changes"][0]["mechanism"]==tag and needs_review(delta)
        reject(lambda: snapshot(base+witness+"\textra"))

    old = snapshot("Partial\tDialog\tx\told\nPartial\tControl\tx\told")
    new = snapshot("Supported\tDialog\tx\tnew\nPartial\tControl\ty\tadded")
    result = compare(old, new)
    assert result["maps"]["HUD"]["missing"] == result["maps"]["HUD"]["added"] == 1
    assert {item["after"] for item in result["changes"]} == {"Supported", "Partial", "Absent"}
    complete = snapshot("Supported\tControl\tx\tverified")
    incomplete = snapshot("Partial\tControl\tx\tunchanged")
    extra = snapshot("Supported\tControl\tx\tverified\nPartial\tDialog\tz\tadded")
    for before, after in ((incomplete, incomplete), (complete, extra), (incomplete, complete)):
        static = compare(before, after)
        static["maps"]["HUD"].update(ui_lost=0, ui_review_added=0)
        assert not needs_review(static)
        assert needs_review(static, require_full=True) == (after != complete)
    unchanged = "Partial\tControl\tmenu[i0]\tobserved\n"
    factory = "ScalarWidgetFactory\tControl\tmenu[2]\tcreated\n"
    link = "WidgetPreflight\tControl\tmenu[2]\tparentA\n"
    link += "LiveOwnerCheck\tControl\tmenu[2]\tparentA\n"
    snapshot(unchanged+factory+link)
    previous = root/"old.csv"
    previous.write_text(manifest.read_text().replace("report.tsv", "old.tsv"))
    report.rename(root/"old.tsv")
    snapshot(unchanged+factory.replace("[2]", "[3]")+link.replace("parentA","parentB"))
    data = compare_files(previous, manifest)
    assert needs_review(data)
    assert not data["changes"] and len(data["ui_changes"]) == 6
    assert data["maps"]["HUD"]["ui_lost"] == data["maps"]["HUD"]["ui_added"] == 3
    assert {row["owner"] for row in data["ui_changes"]} == {"", "parentA", "parentB"}
    snapshot(unchanged+link+factory.replace("created","different explanation"))
    assert not needs_review(compare_files(previous, manifest))
    before = previous.with_name("old.tsv")
    old_bytes = before.read_bytes()
    before.write_bytes(old_bytes.replace(b"Partial", b"Supported"))
    previous.write_text(previous.read_text().replace(hashlib.sha256(old_bytes).hexdigest(),
                                                     hashlib.sha256(before.read_bytes()).hexdigest()))
    regression = compare_files(previous, manifest)
    assert not regression["ui_changes"] and needs_review(regression)
    assert review_counts(regression)["regressed_to_partial"] == 1
    assert review_counts(regression, require_full=True)["Partial"] >= 1
    reject(lambda: snapshot(unchanged+"DelayedFactory48\tControl\tmenu[2]"))
    print("PASS UI regressions remain visible across unchanged Partial verdicts and equal totals")
    transfers = "Displaced48\tControl\tmenu[i0]\tpanel[i0]\t"
    snapshot(unchanged + transfers + "5")
    prior = root/"prior.csv"
    prior.write_text(manifest.read_text().replace("report.tsv", "prior.tsv"))
    report.rename(root/"prior.tsv")
    snapshot(unchanged + transfers + "4")
    lost = compare_files(prior, manifest)
    assert needs_review(lost) and lost["maps"]["HUD"]["ui_lost"] == 1
    assert not lost["changes"] and len(lost["ui_changes"]) == 1
    for invalid in ("", "1", "unknown", "2\n" + transfers + "2"):
        reject(lambda: snapshot(unchanged + transfers + invalid))
    print("PASS displaced writer counts detect a lost assignment on an unchanged owner")
    snapshot(unchanged + "DirectClaim48\tControl\tmenu[i0]\tchecked\n")
    clean = root/"clean.csv"
    clean.write_text(manifest.read_text().replace("report.tsv", "clean.tsv"))
    report.rename(root/"clean.tsv")
    snapshot(unchanged)
    assert needs_review(compare_files(clean, manifest))
    warning = "OverlayReview48\t131\tImplicit image parent after a wait\n"
    snapshot(unchanged + "DirectClaim48\tControl\tmenu[i0]\tchecked\n" + warning)
    changed = compare_files(clean, manifest)
    assert needs_review(changed) and changed["maps"]["HUD"]["ui_review_added"] == 1
    assert not needs_review(compare_files(manifest, clean))
    print("PASS missing assignment ownership and new implicit parents require review independently")
    edge = "RelativeWindow48\tDialog\tside\tmain\n"
    snapshot(unchanged + edge)
    prior = root/"relative.csv"
    prior.write_text(manifest.read_text().replace("report.tsv","relative.tsv"))
    report.rename(root/"relative.tsv")
    snapshot(unchanged + edge.replace("main","other"))
    changed = compare_files(prior,manifest)
    assert needs_review(changed) and not changed["changes"]
    assert {row["owner"] for row in changed["ui_changes"]} == {"main","other"}
    print("PASS changed relative parent is visible even with identical field status")
    claims = "RepeatedClaims48\tControl\ticon\t"
    presence = "ChildPresence48\tControl\titem\t"
    snapshot(unchanged + claims + "3\n" + presence + "panel")
    prior = root/"claims.csv"
    prior.write_text(manifest.read_text().replace("report.tsv","claims.tsv"))
    report.rename(root/"claims.tsv")
    snapshot(unchanged + claims + "2\n" + presence + "replacement")
    changed = compare_files(prior,manifest)
    assert needs_review(changed) and changed["maps"]["HUD"]["ui_lost"]==2
    for invalid in ("", "1", "unknown", "2\n" + claims + "2"):
        reject(lambda: snapshot(unchanged + claims + invalid))
    reject(lambda: snapshot(unchanged + presence))
    print("PASS parent swaps and lost repeated claims survive unchanged coverage counts")
    cell = "ObservedCell48\tDialog\twindows[2]\t"
    snapshot(unchanged + cell + "2")
    prior = root/"cell.csv"
    prior.write_text(manifest.read_text().replace("report.tsv","cell.tsv"))
    report.rename(root/"cell.tsv")
    snapshot(unchanged + cell + "1")
    changed = compare_files(prior,manifest)
    assert needs_review(changed) and changed["maps"]["HUD"]["ui_lost"]==1
    for invalid in ("", "0", "unknown", "1\n" + cell + "1"):
        reject(lambda: snapshot(unchanged + cell + invalid))
    print("PASS a lost writer on a live-only window requires review")
    window = "Supported\tDialog\tw\tverified\nRegisteredWindow49\tDialog\tw\tDialogSetVisible"
    snapshot(window)
    reject(lambda: snapshot(window.replace("RegisteredWindow49\tDialog", "RegisteredWindow49\tControl")))
    reject(lambda: snapshot(window.replace("DialogSetVisible", "")))
    print("PASS registered window evidence requires a dialog and its effect set")
    report.write_bytes(b"changed")
    reject(lambda: read_manifest(manifest))
    reject(lambda: snapshot("Partial\tDialog\tx\nSupported\tDialog\tx"))
    reject(lambda: compare(old, {}))
    reject(lambda: compare({**old,"extra":old["HUD"]}, {**new,"extra":("other","",{})}))
print("PASS static comparison separates disappeared fields, additions and support transitions")
