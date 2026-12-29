"""A cursor candidate can only own a separately journalled typed child."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.compiler.live_owners import guarded_children, resolve
from ums_scenario.templates import galaxy
from widget_vm48 import install
import quickjs

source="""int gv_panel;int gv_button;
void show(){
DialogCreate(500,400,c_anchorCenter,0,0,true);
gv_panel=DialogLastCreated();
Foreign();
DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
gv_button=DialogControlLastCreated();
}
"""

def audit(text, stop=90):
    tree=index(text)
    assert not tree["errors"]
    fields={"gv_panel":"Dialog","gv_button":"Control"}
    owners=resolve(tree,fields)
    assert not owners
    raw,log={},[]
    builders={"gv_panel":"build();"}
    alternatives={"gv_panel":("build();",1,stop)}
    guarded_children(tree,fields,{},builders,alternatives,owners,raw,log,text)
    assert not resolve(tree,fields)
    return owners,raw,log

owners,raw,log=audit(source)
assert owners=={"gv_button":"gv_panel"} and raw=={"gv_button":"c_triggerControlTypeButton"}
assert log==["SplitChild48\tControl\tgv_button\tgv_panel","CursorGuard49\tControl\tgv_button\tgv_panel"]
assert not audit(source,1000)[0]
for invalid in ("Wait(1.0, c_timeGame);", "DialogDestroy(gv_panel);", "TriggerExecute(t,true,false);"):
    assert not audit(source.replace("Foreign();",invalid))[0]
assert not audit(source.replace("Foreign();","Foreign(); gv_panel=0;"))[0]

hidden=source+"void hide(){UMSL47_HideDialog(gv_panel);}"
assert not audit(hidden)[0]
assert audit(hidden+galaxy("RetainDialog"))[0]==owners
assert not audit(hidden+galaxy("RetainDialog").replace("DialogSetVisible","Other"))[0]

# A comment must not confer the runtime wrapper's lifetime guarantee.
spoof = hidden+"/*"+galaxy("RetainDialog")+"*/\n"+galaxy("RetainDialog").replace("DialogSetVisible","Other")
assert not audit(spoof)[0]

vm=quickjs.Context()
vm.eval("""
let errors=[];
function DialogControlGetDialog(id){return id+10;}
function DataTableSetString(_,key,v){errors.push(key);}
""")
install(vm,galaxy("LiveOwner"))
assert vm.eval('UMSF48_LiveOwner("b",1,11,true)')
assert vm.eval('UMSF48_LiveOwner("b",0,0,true)')
assert not vm.eval('UMSF48_LiveOwner("b",1,12,true)')
assert not vm.eval('UMSF48_LiveOwner("b",1,0,false)')
assert vm.eval('errors.join(",")')=="UMS.Block,UMS.VerifyError"

from ums_scenario.verification.live_owners import verify_live_owners
for bad in (log+["Supported\tControl\tgv_button\tBad proof"],
            [log[-1],"Partial\tControl\tgv_button\tMissing parent"]):
    try:
        verify_live_owners([],{},bad)
    except ValueError as exc:
        assert "Unverified dialog cursor" in str(exc)
    else:
        raise AssertionError(bad)

from ums_scenario.analysis.cursor_dependencies import add_library, describe, witness
graph = {}
add_library(graph,"LibSample",index("""
void Leaf(){ UnitRemove(null); }
void Rec(){ Rec(); Leaf(); }
void Foreign(){ Rec(); }
"""))
assert witness(graph,"Foreign")=="Foreign -> Rec -> Leaf -> UnitRemove"
before=log.copy()
describe(index(source)["widgets"],graph,log)
assert log[:-1]==before and log[-1].endswith("Foreign/0\tLibSample\tForeign -> Rec -> Leaf -> UnitRemove"),log
add_library(graph,"LibOther",index("void Foreign(){}"))
assert not witness(graph,"Foreign")
describe(index(source)["widgets"],graph,log)
assert log[-1].endswith("ambiguous\tNo proven cursor contract")
print("PASS external cursor evidence with cycles and ambiguous providers")
