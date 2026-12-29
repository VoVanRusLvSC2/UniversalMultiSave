"""Share external code across the script-only staging boundary and nowhere else."""
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch
import os

import scenario_bind
from ums_scenario.analysis.dependencies import (
    dependency_files, dependency_scope, effect_report, library_cinema, library_helpers,
)


@dependency_scope
def child(dependencies=()):
    return dependencies, dependency_files(), library_helpers()


@dependency_scope
def inspect(dependencies=()):
    assert len(dependencies) == 1
    assert library_cinema("void Start(){ PlayStory(); }")
    assert not library_cinema('void Start(){ Print("PlayStory()"); }')
    assert "Possible suspension via dependency" in effect_report("void Start(){ PlayStory(); }")
    previous = dependency_files()
    source = dependencies[0] / "Actor.GALAXY"
    before = source.read_bytes()
    try:
        source.write_text("void Other(){}", "utf8")
        roots, files, helpers = child(dependencies)
        assert files is previous and roots == dependencies
        assert "PlayStory" in helpers and "Other" not in helpers
    finally:
        source.write_bytes(before)


raw = """include "TriggerLibs/NativeLib"
trigger pending;
bool Work(bool test,bool run) {
    if (!run) { return true; }
    DelayPurchase();
    return true;
}
void InitMap () {
    libNtve_InitLib();
    pending=TriggerCreate("Work");
    TriggerAddEventChatMessage(pending,c_playerAny,"-job",true);
}
"""
with TemporaryDirectory() as work:
    folder = Path(work)
    mod = folder / "Episode.SC2Mod"
    mod.mkdir()
    external = mod / "Actor.GALAXY"
    external.write_text("void PlayStory(){ WaitForCutsceneToEnd(movie); }\n"
                        "void DelayPurchase(){ Wait(2,c_timeGame); Credit(); }", "utf-8-sig")
    with patch.dict(os.environ, {"UMS_GALAXY_SOURCES": str(mod)}):
        inspect([mod, mod])
        assert child()[0] == (mod,)
    assert not dependency_files() and not library_helpers()

    src = folder / "Original.SC2Map"
    src.mkdir()
    (src / "MapInfo").write_bytes(Path("UniversalMultiSave_Test.SC2Map/MapInfo").read_bytes())
    (src / "ComponentList.SC2Components").write_text("<Components/>", "utf8")
    (src / "DocumentInfo").write_text("<DocInfo/>", "utf8")
    (src / "MapScript.galaxy").write_text(raw, "utf8")
    out = folder / "Result.SC2Map"
    revision = "112233445566778899aabbcc"
    with patch.object(scenario_bind, "generate", wraps=scenario_bind.generate) as generate:
        scenario_bind.expand(src, out, expanded=True, dependencies=[mod], revision=revision)
    assert generate.call_args.kwargs["revision"] == revision
    text = (out / "MapScript.galaxy").read_text("utf8")
    assert text.count("Credit();") == 1 and "UMSW_Park(" in text
    assert "CustomWait\t1" in out.with_suffix(".tsv").read_text("utf-8-sig")
    assert not (src / "Triggers").exists() and (src / "MapScript.galaxy").read_text("utf8") == raw
    assert not dependency_files() and not library_helpers()
print("PASS shared library snapshot, cinematic reachability, staged wait and revision propagation")
