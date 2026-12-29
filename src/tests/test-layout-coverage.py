"""Check the read-only CLI inventory using real Galaxy and SC2Layout files."""
from pathlib import Path
from tempfile import TemporaryDirectory

from scenario_bind import coverage


with TemporaryDirectory() as tmp:
    root = Path(tmp) / "Map.SC2Map"
    root.mkdir()
    script = '''void InitMap() {
        // DialogControlHookup(1, "OnlyComment")
        DialogControlHookup(
          Get(gv_data[Player(1)], 2),
          "$Shop/Top/Buy");
        DialogControlHookup(2, "Buy");
        DialogControlHookup(3, gv_prefix + "Top/Buy");
        SetVisible(DialogControlHookup(4, "Missing"), Players(), true);
        Wait(2.0, c_timeGame);
    }
    '''
    (root / "MapScript.galaxy").write_text(script, encoding="utf-8-sig")
    (root / "Triggers").write_text(
        "<TriggerData><Element><ScriptCode/></Element></TriggerData>", encoding="utf-8")
    (root / "Shop.SC2Layout").write_text(
        '<Desc><Frame name="Top"><Frame name="Buy"/></Frame>'
        '<Frame name="Bottom"><Frame name="Buy"/></Frame></Desc>', encoding="utf-8")
    (root / "Broken.SC2Layout").write_text('<Desc><Frame name="Missing"/>', encoding="utf-8")
    report = coverage(root)
    assert report["guiCustomBlocks"] == 1
    assert len(report["risks"]) == 1 and "Broken.SC2Layout" in report["risks"][0]
    assert [b["status"] for b in report["layoutBindings"]] == [
        "Matched", "Ambiguous", "External or dynamic", "External or dynamic"]
    assert report["layoutBindings"][0]["matches"] == [["Shop.SC2Layout", "Top/Buy"]]
    info = report["files"]["MapScript.galaxy"]
    assert info["functions"]["InitMap"]["waits"] == 1
    assert info["globals"] == ["gv_data", "gv_prefix"]
    assert len(info["bindings"]) == 4
    assert info["bindings"][3] == 'DialogControlHookup(4, "Missing")'
    assert (root / "MapScript.galaxy").read_text("utf-8-sig") == script
    print("PASS layout coverage preserves paths, ambiguity and dynamic target expressions")
