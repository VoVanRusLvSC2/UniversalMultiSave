"""A new scalar factory must preserve the original generation-checked writer."""
from hashlib import sha256
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from compare_scenario_reports import compare_files
from recheck_archives import compare_baseline


def manifest(path, rows):
    blob = ("\n".join(rows)+"\n").encode()
    report = path.with_suffix(".tsv")
    report.write_bytes(blob)
    path.write_text("map,revision,report,sha256\nHUD,"+path.stem+","+report.name+","+sha256(blob).hexdigest()+"\n")


with TemporaryDirectory() as work:
    old, current = [Path(work)/(name+".csv") for name in ("before","after")]
    window = "Supported\tDialog\thost\tregistered"
    manifest(old,[window,"Partial\tControl\ticon\tObserve","DirectClaim48\tControl\ticon\toriginal"])
    evidence = [
        "ScalarWidgetFactory\tControl\ticon\tchecked",
        "ScalarWidgetFactory\tDialog\thost\tchecked",
        "OwnedPosition\tControl\ticon",
        "WidgetPreflight\tControl\ticon\thost",
        "WidgetPreflight\tDialog\thost\t-",
        "RegisteredControl49\tControl\ticon\thost\tc_triggerControlTypeImage\tconstructor",
        "RegisteredWindow49\tDialog\thost\tDialogSetVisible",
    ]
    fields = [window,"Supported\tControl\ticon\tregistered"]
    manifest(current,fields+evidence)
    assert compare_baseline(old,current,verified={"HUD":{"verifiedPriorClaims":["icon"]}})["HUD"]["ui_migrated"]==1
    for claims in ([],["peer"],["icon","icon"]):
        try:
            compare_baseline(old,current,verified={"HUD":{"verifiedPriorClaims":claims}})
        except ValueError:
            continue
        raise AssertionError("Missing or repeated packed claim accepted")
    for row in evidence:
        manifest(current,fields+[r for r in evidence if r!=row])
        assert compare_files(old,current)["maps"]["HUD"]["ui_lost"]==1,row
    manifest(current,fields+[r.replace("icon\thost","icon\twrong") for r in evidence])
    assert compare_files(old,current)["maps"]["HUD"]["ui_lost"]==1
    manifest(old,["Partial\tDialog\thost\tObserve","DirectClaim48\tDialog\thost\toriginal"])
    family=evidence+["DelayedFactory48\tControl\ticon\thost"]
    manifest(current,fields+family)
    assert compare_baseline(old,current,verified={"HUD":{"verifiedPriorClaims":["host"]}})["HUD"]["ui_migrated"]==1
    try:
        compare_baseline(old,current,verified={"HUD":{"verifiedPriorClaims":["icon"]}})
    except ValueError:
        pass
    else:
        raise AssertionError("A child stamp cannot replace the original dialog writer")
    for row in family:
        manifest(current,fields+[r for r in family if r!=row])
        assert compare_files(old,current)["maps"]["HUD"]["ui_lost"]==1,row
    manifest(current,fields+family+["WidgetPreflight\tControl\tother\thost"])
    assert compare_files(old,current)["maps"]["HUD"]["ui_lost"]==1
print("PASS scalar migration requires matching ownership, preflight and independent packed evidence")
