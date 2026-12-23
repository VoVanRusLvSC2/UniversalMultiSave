from ums_scenario.analysis.external_state import mixed_layout_members
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate

root = "libTest_gv_Mixed"
fields = [["lv_panel", "int", [], 1], ["lv_input", "int", [], 2],
          ["lv_passwords", "int", ["8"], 3], ["lv_permissions", "string", [], 4]]
gui = [("Panel", "control"), ("Input", "control"), ("Passwords", "int"), ("Permissions", "string")]
panel = root + ".lv_panel"
hooks = {panel: [[[], "c_triggerControlTypePanel", '"UIContainer/Panel"']],
         root + ".lv_input": [[[], "c_triggerControlTypeEditBox", '"UIContainer/Input"']]}
members = mixed_layout_members(root, fields, gui, hooks)
assert members == {panel: hooks[panel]}
assert not mixed_layout_members(root, fields, gui[::-1], hooks)
assert not mixed_layout_members(root, fields, [("Panel", "int"), *gui[1:]], hooks)
assert not mixed_layout_members(root, fields, gui, {panel: hooks[panel] * 2})
state = ScriptState(rows=[(panel, "Control", [])], stock_members=members)
code, report = generate("", (), (), expanded=True, scripts=state)
assert panel in code and "UMSX_DialogControlHookupStandard" in code
assert "UMSX_Control" in code and "LayoutBinding" in report
assert all(x not in code for x in ("lv_passwords", "lv_permissions", "lv_input"))
print("PASS mixed library panel binding stays separate from input, permission and password fields")

from tempfile import TemporaryDirectory
from pathlib import Path
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts

with TemporaryDirectory() as work:
    folder = Path(work)
    mod = folder / "Mods" / "Example.SC2Mod"
    body = mod / "Base.SC2Data"
    body.mkdir(parents=True)
    (folder / "DocumentInfo").write_text("<Doc><Dependencies><Value>file:Mods/Example.SC2Mod</Value></Dependencies></Doc>")
    elements = "".join(
        f'<Element Type="Variable" Id="{label}"><Identifier>{label}</Identifier>'
        f'<VariableType><Type Value="{semantic}"/></VariableType></Element>'
        for label, semantic in gui
    )
    refs = "".join(f'<Variable Type="Variable" Id="{label}"/>' for label, _ in gui)
    (mod / "Triggers").write_text(
        '<TriggerData><Library Id="Test"><Element Type="Variable" Id="A"><Identifier>Mixed</Identifier>'
        '<VariableType><Type Value="struct"/><TypeElement Type="Structure" Id="Record"/></VariableType></Element>'
        f'<Element Type="Structure" Id="Record">{refs}</Element>{elements}</Library></TriggerData>'
    )
    (body / "LibTest_h.galaxy").write_text("""
struct libTest_gs_Options {
    int lv_panel;
    int lv_input;
    int[8] lv_passwords;
    string lv_permissions;
};
libTest_gs_Options libTest_gv_Mixed;
""")
    (body / "LibTest.galaxy").write_text("""
void InitPanel() {
    libTest_gv_Mixed.lv_panel = DialogControlHookupStandard(c_triggerControlTypePanel, "UIContainer/Panel");
    libTest_gv_Mixed.lv_input = DialogControlHookupStandard(c_triggerControlTypeEditBox, "UIContainer/Panel/Input");
}
""")
    consumer = 'include "LibTest"\nvoid InitMap(){ libTest_gv_Mixed.lv_permissions = ""; }'
    state = scan_scripts(ET.Element("TriggerData"), consumer, {}, folder, [folder])
    assert state.rows == [(panel, "Control", [])], (state.rows, state.warnings)
    assert panel in state.stock_members
    assert sum(line.startswith("ExternalUnboundMember") for line in state.warnings) == 3
    assert any(line.startswith("ExternalSkipped") for line in state.warnings)
print("PASS external library XML, AST and map references agree before projecting a control")
