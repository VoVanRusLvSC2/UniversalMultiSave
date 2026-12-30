"""Check both linked exports together, including same-ID nested libraries."""
from pathlib import Path
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET

from ums_scenario.analysis.call_graph import current_effects
from ums_scenario.frontend.recovery_ast import _analysis
from ums_scenario.native import core

SOURCE = '''bool gt_Start_Func(bool a, bool b) {
    libA55E0401_gf_LoadUMS("World_7", "Demo", 1);
    return true;
}'''
XML = '''<TriggerData>
<Root><Item Type="CustomScript" Id="W"/><Item Type="Trigger" Id="T"/></Root>
<Element Type="Trigger" Id="T">
    <Action Type="FunctionCall" Id="L"/>
    <!-- Keep this comment -->
    <Action Type="FunctionCall" Id="A"/>
</Element>
<Element Type="FunctionCall" Id="L"><FunctionDef Library="A55E0401" Id="40E86460"/></Element>
<Element Type="FunctionCall" Id="A"><FunctionDef Library="Ntve" Id="00000042"/><Parameter Library="Ntve" Id="Preset"/></Element>
<Element Type="FunctionCall" Id="Lost"><FunctionDef Library="Campaign" Id="Q"/></Element>
<Library Id="A55E0401"><Element Type="FunctionCall" Id="A"><FunctionDef Library="Ntve" Id="00000042"/></Element></Library>
<Library Id="Other"><Element Type="FunctionCall" Id="A"><FunctionDef Library="Ntve" Id="00000042"/></Element></Library>
</TriggerData>'''


def link(xml, expanded=True):
    return core.export_scenario(
        _analysis(), current_effects(), xml, SOURCE,
        ("World_7", "void UMS_BindScenario() { if (1 < 2) { } }", "", "", None),
        ("L", set(), True, "W", [("Campaign", "TriggerLibs/Campaign")], expanded, False),
    )


game, xml, report = link(XML)
assert game.count("UMS_BindScenario();") == 1
assert '<!-- Keep this comment -->' in xml
root = ET.fromstring(xml)
assert [n.get("Id") for n in root.find("Root")] == ["W", "AB170000", "T"]
assert [n.get("Id") for n in root.findall("Element/Action")] == ["L", "AB170001", "A"]
assert root.find("Element[@Id='Lost']") is None
assert root.find("Element[@Id='A']/Parameter").get("Library") == "Ntve"
assert root.find("Library[@Id='A55E0401']/Element/FunctionDef").get("Library") == "Ntve"
for owner in (root, root.find("Library[@Id='Other']")):
    ref = owner.find("Element[@Id='A']/FunctionDef")
    assert ref.get("Library") == core.OBSERVER_API and ref.get("Id") == core.observer_id("TimerStart")
assert 'include "TriggerLibs/Campaign"' in root.findtext("Element[@Id='AB170000']/ScriptCode")
assert "libCampaign_InitLib();" in root.findtext("Element[@Id='AB170001']/ScriptCode")
assert "Cleanup\tDetached GUI nodes\t1\n" in report
assert "WorkerLibraries\t1\tCampaign\n" in report
_, simple, report = link(XML, False)
assert 'Id="Lost"' in simple and "WorkerLibraries" not in report
for bad in (xml, XML.replace('Id="L"/>', 'Id="L"/><Action Id="L"/>'), XML.replace('Id="L"/>', 'Id="X"/>')):
    try:
        link(bad)
    except ValueError:
        continue
    raise AssertionError("Invalid GUI linkage accepted")
print("PASS native scenario export, GUI scope, reachability, startup order and library fallback")

# A missing subscription must fail before touching an existing playable copy.
with TemporaryDirectory() as work:
    source, target = Path(work) / "Input.SC2Map", Path(work) / "Output.SC2Map"
    target.write_bytes(b"previous")
    facts, placed = _analysis().placed_plan(SOURCE, [], {"7"})
    assert not placed
    try:
        core.complete_scenario(
            _analysis(), current_effects(), (source, target, "World_7", [1]), XML, SOURCE,
            ("void UMS_BindScenario() {}", "", "", None), ("L", set(), [], False),
            ("", ""), [], ([], set(), False),
            dict(hooks={}, panels=[], facts=facts, modes={}, repaint="", visual_report="",
                 event_report="", wait_report="", clocks="", has_workers=False, camera=False,
                 required=[("UnitDies", "gt_Death", "7", "", False)]),
        )
    except ValueError as exc:
        assert "Missing generated subscription gt_Death UnitDies on placed unit 7" in str(exc), exc
    else:
        raise AssertionError("Missing listener accepted")
    assert target.read_bytes() == b"previous"
    assert not target.with_suffix(".tsv").exists()
print("PASS missing placed listener rejected before scenario publication")
