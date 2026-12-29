"""An assignment in a mod must resolve to the original declaration."""
from pathlib import Path
from tempfile import TemporaryDirectory

from ums_scenario.analysis.external_state import reference_targets


source = """trigger gt_Ready;
trigger handler;
region area;
void Init(){handler=gt_Ready;area=RegionFromId(14);}
"""

with TemporaryDirectory() as folder:
    root = Path(folder)
    (root / "Regions").write_text('<regions><region id="14"/></regions>')

    def prove(body):
        return reference_targets(body, {"handler": "trigger", "area": "region"}, root)

    valid = {"area": (14,), "handler": ("gt_Ready",)}
    assert prove(source) == valid
    assert prove(source + "void Other(trigger gt_Ready){}") == valid
    for changed in (
        source.replace("Init()", "Init(trigger gt_Ready)"),
        source.replace("handler=gt_", "trigger gt_Ready;handler=gt_"),
        source.replace("trigger handler;", "trigger handler;trigger handler;"),
        source.replace("trigger gt_Ready;", "trigger[3] gt_Ready;"),
        source + "trigger gt_Ready;",
    ):
        assert prove(changed) == {"area": (14,)}, changed
    for changed in (
        source + "region RegionFromId(int i){return null;}",
        source + "void Next(){ area=RegionFromId(99); }",
        source + "void Next(){ area=ChooseRegion(); }",
    ):
        assert prove(changed) == {"handler": ("gt_Ready",)}, changed
print("PASS external aliases respect declaration uniqueness, owner scope and all assignment branches")
