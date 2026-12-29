"""An external helper may preserve the UI cursor without being replayable."""
from ums_scenario.analysis.dialog_roots import LibraryGraph, linked_tree
from ums_scenario.analysis.cursor_dependencies import add_library
from ums_scenario.analysis.cursor_flow import linked_widgets
from ums_scenario.analysis.object_registry import describe_partial
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.verification.dialog_roots import verify
from ums_scenario.parser.lexer import tokens


source = """
include "LibX"
trigger start;
int gv_panel;
int gv_button;
bool Boot(bool test,bool run){
    int result;
    if(!run){return true;}
    DialogCreate(10,20,c_anchorCenter,0,0,false);
    gv_panel=DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(gv_panel,150,40,c_anchorCenter,0,0,StringToText(""),StringToText("Click"),"");
    gv_button=DialogControlLastCreated();
    result=Imported(null);
    DialogControlCreate(gv_panel,c_triggerControlTypeImage);
    return true;
}
void Init(){
    start=TriggerCreate("Boot");
    TriggerAddEventMapInit(start);
}
"""
body = """
int Read(unit u){UnitRemove(u); return 1;}
int Imported(unit u){return Read(u);}
"""


def prove(script=source, library=body, outside=()):
    graph = LibraryGraph()
    graph.providers["LibX"] = library
    add_library(graph, "LibX", index(library))
    rows = []
    tree = linked_tree(script, graph, outside, rows)
    if tree:
        details = ["Partial\tControl\tgv_button\tRequires a dedicated factory"]
        describe_partial(script, details, external=outside, cursor_tree=tree)
        assert "cursor_failures" not in details[-1] and "c_triggerControlTypeButton" in details[-1]
        facts = linked_widgets(tree["widgets"], set(outside))
        assert any(facts["widgetOwners"][r[0]][0]=="gv_button" for r in facts["rawControls"])
    return rows


# The symbol index may know a second declaration before the corresponding
# provider source is available. The outer import is still unique.
partial = LibraryGraph()
partial.providers["LibX"] = body
add_library(partial, "LibX", index(body))
add_library(partial, "Other", index("int Read(unit u){return 9;}"))
assert partial["Read"] is None and partial["Imported"]
assert not linked_tree(source, partial, (), [])

before = index(source)
proof = prove()
assert proof and index(source) is before and not before["widgets"]["flowControls"]
for call in ("Unknown();","Wait(0,c_timeGame);","DialogControlLastCreated();",
             "UnitRemove(u,u);","Read(u);","TriggerExecute(start,true,true);"):
    assert not prove(library=body.replace("UnitRemove(u);",call)), call
for extra in ("trigger t; bool Other(bool a,bool b){DialogControlLastCreated();return true;}",
              "void More(){TriggerAddEventUnitCreated(start,null);}", 'include "Missing"',
              "void UnitRemove(unit u){}"):
    assert not prove(source+extra), extra
for name in ("UnitRemove","Imported","Read"):
    assert not prove(outside={name})
assert not prove(source.replace("Imported(null)","Imported(null, null)"))
assert prove()==proof
words = lambda s: [t.text for t in tokens(s)]
verify(words(source),proof)
verify(words(source.replace("Imported(null)", "Imported(Imported(UnitFromId(1)))")), proof)
for broken in (source.replace("Imported(null)","Other(null)"),
               source.replace("Imported(null)","Imported(null, null)"),
               source.replace("Imported(null)","Imported(Imported(null, null))"),
               source.replace("Imported(null)","Imported(null,)"),
               source+"int Imported(unit u){return 1;}",
               source.replace("TriggerAddEventMapInit","TriggerAddEventUnitCreated")):
    try:
        verify(words(broken),proof)
    except ValueError:
        continue
    raise AssertionError("Packed dependency drift accepted")
print("PASS external call closure, concurrent cursor readers, shadowing and cache isolation")

# Inventory creation can raise unit events, so the signature alone does not
# authorize a cursor proof when runtime readers exist.
inventory = source.replace('include "LibX"', '').replace("result=Imported(null);",
    'UnitInventoryCreate(null,"Item");')
receipt = []
assert linked_tree(inventory, LibraryGraph(), set(), receipt)
verify(words(inventory),receipt)
for bad in (inventory+'void Other(){DialogControlLastCreated();}',
            inventory.replace('null,"Item"','null'),
            inventory.replace('TriggerAddEventMapInit','TriggerAddEventUnitCreated')):
    assert linked_tree(bad, LibraryGraph(), set(), []) is None
print("PASS startup inventory call, signature and asynchronous reader exclusions")

from ums_scenario.catalog.cursor_natives import cursor_helpers, startup_actions
from ums_scenario.frontend.recovery_ast import _signatures
import json

core=json.loads(_signatures())["core"]
for helper, dep in (("ShowHideUnit","UnitSetState"),
                    ("ShowHideDoodadsInRegion","ActorScopeKill"),
                    ("CreatePingFacingAngle","PointSetHeight"),
                    ("CreateUnitsAtPoint2","PointGetFacing"),
                    ("CreateUnitsWithDefaultFacing","RandomFixed")):
    full="libNtve_gf_"+helper
    helpers=dict(cursor_helpers(core))
    assert dep in helpers[full][1],helper
    changed={**core,dep:["void"]}
    assert full not in dict(cursor_helpers(changed)),helper

operation="UnitGroupIssueOrder"
metadata={"sdk":core[operation], "editor97563":core[operation], "sources":["natives.galaxy"]}
assert dict(startup_actions({operation:metadata},core))=={operation:3}
assert not dict(startup_actions({operation:dict(metadata,editor97563=["void"])},core))
assert not dict(startup_actions({operation:dict(metadata,sources=[])},core))
order=inventory.replace('UnitInventoryCreate(null,"Item")','UnitGroupIssueOrder(null,null,0)')
assert linked_tree(order, LibraryGraph(), set(), [])
assert not linked_tree(order, LibraryGraph(), {operation}, [])
print("PASS imported helper dependencies, group orders and mismatched native signatures")

# Relinking must match fresh whole-map analysis, including UTF-16 ranges
# after non-BMP text. Independent links must never mutate the cached tree.
from ums_scenario.frontend.recovery_ast import _parser_input, _ranges, _vm, relink_widgets

for prefix in ("", '// \U0001f680\n/* comment */\n'):
    script = prefix + source
    text = _parser_input(script)
    base = index(script)
    assert not base["stockRecipes"]
    pristine = json.dumps(base)
    for contracts in ([["Imported", [1, ["UnitRemove"]]]], []):
        expected = _ranges(text, json.loads(_vm().get("umsTree")(text, False, json.dumps(contracts))))
        result = relink_widgets(text, base, contracts)
        assert result == expected and result["functions"] is base["functions"]
        assert relink_widgets(script, base, contracts) == expected
        assert json.dumps(base) == pristine
    assert relink_widgets(text, dict(base, errors=["bad input"]), []) is None
print("PASS linked widget projection matches full index and preserves offsets")
