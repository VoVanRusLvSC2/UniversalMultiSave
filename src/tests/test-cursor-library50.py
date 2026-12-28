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
