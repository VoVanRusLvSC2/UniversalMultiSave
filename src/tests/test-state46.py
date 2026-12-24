"""State discovered at declaration sites and live values at suspension sites."""
from pathlib import Path
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET

from ums_scenario.analysis.data_classes import data_inventory, durable_widgets, native_classes
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.compiler.frames import frame_io
from ums_scenario.compiler.regions import placed_regions
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.waits import wait_worker


project = {
    Path("types.galaxy"): """typedef int[3] Scores;
        typedef Scores Series;
        struct Row { Series rounds; datetime stamp; };""",
    Path("state.galaxy"): """Row[2] saved; void F(region zone) { sound cue; }""",
}
state = scan_scripts(ET.fromstring("<TriggerData/>"), "", project)
assert state.rows == [
    ("saved[i0].rounds[i1]", "int", [("i0", "2"), ("i1","3")]),
    ("saved[i0].stamp", "datetime", [("i0", "2")]),
], state.rows
report = data_inventory(project)
assert "TypeAlias\tSeries\tScores" in report
assert "DataClass\tRow\tAggregate" in report
assert "DataClass\tsound\tNoGenericCodec\tglobal=0 member=0 localOrParameter=1" in report
assert "void" not in native_classes() and {"actor","aifilter","bank","wave","datetime"} <= native_classes().keys()
adapter, _ = generate("", (), (), scripts=state)
assert "DateTimeToInt(saved[i0].stamp)" in adapter
assert "if (saved[i0].stamp!=null)" in adapter and "saved[i0].stamp=null;" in adapter
assert "saved[i0].stamp=IntToDateTime(" in adapter
print("PASS AST alias chain, nested array and datetime storage across includes")

ui = """
int gv_panel; int[3] gv_tab;
void Open() {
    DialogCreate(1,2,3,4,5,false);
    gv_panel = DialogLastCreated();
    DialogControlCreate(gv_panel, c_triggerControlTypeButton);
    gv_tab[1] = DialogControlLastCreated();
    DialogControlSetEnabled(gv_tab[1], PlayerGroupAll(), false);
    DialogDestroy(other);
}
"""
assert durable_widgets([ui]) == {"gv_panel":"Dialog", "gv_tab[]":"Control"}
for act in ("DialogDestroy(gv_panel);", "Other(gv_panel);", "DialogDestroyAll();",
            "x=gv_panel;", "DialogDestroy(DialogLastCreated());", "Other(gv_tab);",
            "gv_tab[2]=Alias();", "DialogControlDestroy(gv_tab[0]);"):
    facts = durable_widgets([ui, "void More(){"+act+"}"])
    assert "gv_tab[]" not in facts, (act, facts)
print("PASS unrelated dialog removal, parent destruction, aliases and foreign array escapes")

body = """
datetime stamp;
region edge;
// Actions
if (!runActions) { return true; }
stamp=CurrentDateTimeGet();
edge=RegionFromId(7);
Wait(0.5,c_timeGame);
Use(stamp,edge,EventUnitRegion());
return true;
"""
worker = wait_worker("Task",body,1)
assert worker[2] == {"datetime":1, "region":2}, worker[2]
with TemporaryDirectory() as work:
    path = Path(work)/"Regions"
    path.write_text('<Regions><region id="7"/><region id="35"/></Regions>')
    ids = placed_regions(path.parent)
    assert ids == (7,35)
    path.write_text('<Regions><region id="2"/><region id="2"/></Regions>')
    assert placed_regions(path.parent) == ()
runtime = frame_io({1:("gt_Test",*worker)},0,regions=ids)
verify_worker(runtime)
assert "area==RegionFromId(7)" in runtime and "key==37" in runtime
assert "UMSW_ValidRegion(UMS_LoadInt(k+" in runtime
assert "Unbound dynamic region" in runtime
assert "DateTimeToInt(uwDatadatetime1[i])" in runtime
assert "UMSW_LoadRegion(k)" in runtime
print("PASS EventUnitRegion, local region IDs and datetime frame roundtrip generation")

from ums_scenario.analysis.external_state import external_state
from ums_scenario.analysis.data_classes import guard_widgets
from ums_scenario.analysis.globals import ScriptState

src = ui.replace("DialogDestroy(other);", "DialogDestroy(DialogLastCreated());")
script = {Path("owned.galaxy"): "// emoji " + chr(0x1F310) + "\n" + src}
state = ScriptState()
guard_widgets("",script,state)
assert state.guarded_widgets == {"gv_panel":"gv_panel","gv_tab[]":"gv_panel"}, state.guarded_widgets
assert "true); DialogDestroy(DialogLastCreated());" in next(iter(script.values()))
assert not durable_widgets([src])
assert not durable_widgets([ui, "void More(){Drop(gv_panel);}"])
print("PASS late destroy tombstone in owned include, UTF-16 offsets and alias rejection")

with TemporaryDirectory() as work:
    folder=Path(work)
    mod=folder/"Mods"/"M.SC2Mod"
    body=mod/"Base.SC2Data"
    body.mkdir(parents=True)
    (folder/"DocumentInfo").write_text("<Doc><Dependencies><Value>file:Mods/M.SC2Mod</Value></Dependencies></Doc>")
    xml = '<TriggerData><Library Id="Test">'
    declarations = []
    uses = []
    for name, kind, value in [("Stage","int","int"),("Window","int","dialog"),
                              ("Count","int","preset"),("Members","playergroup","playergroup")]:
        xml += f'<Element Type="Variable" Id="{name}"><Identifier>{name}</Identifier><VariableType><Type Value="{value}"/></VariableType></Element>'
        declarations.append(f"{kind} libTest_gv_{name};")
        uses.append(f"Use(libTest_gv_{name});")
    (mod/"Triggers").write_text(xml+"</Library></TriggerData>")
    (body/"LibTest_h.galaxy").write_text("\n".join(declarations))
    warnings=[]
    fields=external_state(folder,'include "LibTest"\n'+" ".join(uses),[folder],warnings)
    assert [v[1] for v in fields]==["libTest_gv_Stage","libTest_gv_Count","libTest_gv_Members"], warnings
    assert [line.split("\t")[2] for line in warnings if line.startswith("ExternalSkipped")]==["libTest_gv_Window"]
    assert any("libTest_gv_Count" in line and "AST preset" in line for line in warnings)
adapter, _ = generate("playergroup gv_team;",[],[])
assert "mask=-1" in adapter and "if (mask==-1) { gv_team=null;" in adapter
print("PASS external XML value classification, dialog exclusion and typed integer preset binding, null group restoration")
