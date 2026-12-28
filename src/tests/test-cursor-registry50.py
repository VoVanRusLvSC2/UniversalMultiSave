"""Storing a trigger for enablement alone must not obscure a UI publication."""
import json
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from build_cursor_messages import messages
from ums_scenario.frontend.recovery_ast import index, _signatures
from ums_scenario.analysis.cursor_flow import linked_widgets
from ums_scenario.catalog.cursor_natives import cursor_helpers, trigger_subscriptions
from ums_scenario.catalog.cursor_messages import MESSAGES

core=json.loads(_signatures())["core"]
helpers=dict(cursor_helpers(core))
assert all("libNtve_gf_"+name in helpers for name in MESSAGES)
assert "libNtve_gf_SetRotation" not in dict(cursor_helpers(dict(core,FixedToString=["string"])))
assert "libNtve_gf_SetFacing" in helpers
assert "libNtve_gf_MakeModelFaceAngle" not in dict(cursor_helpers(dict(core,Cos=["fixed"])))
assert "libNtve_gf_SetPlayerGroupAlliance" not in dict(cursor_helpers(dict(core,PlayerSetAlliance=["void"])))

# Construct a small source inventory independently of the local SDK dump.
decl = 'string libNtve_gf_Outer(fixed a){return libNtve_gf_Inner(a);}'
inner = 'string libNtve_gf_Inner(fixed a){return FixedToString(a, c_fixedPrecisionAny);}'
sample = dict(core, libNtve_gf_Outer=["string","fixed"],libNtve_gf_Inner=["string","fixed"])
assert messages(decl+inner,sample)=={"Inner":("string fixed","FixedToString"),"Outer":("string fixed","Inner")}
for text in (inner.replace("FixedToString(a, c_fixedPrecisionAny)","libNtve_gf_Outer(a)"),
             inner.replace("a, c_fixedPrecisionAny","a"), inner.replace("return","Wait(0,c_timeGame);return"),
             inner.replace("a, c_fixedPrecisionAny","a, DialogControlLastCreated()"),
             inner.replace("a, c_fixedPrecisionAny","a, gv_precision")):
    assert not messages(decl+text,sample)

source="""
int gv_root;
int gv_item;
trigger gt_init;
trigger gt_update;
trigger[8] gv_list;
int gv_index;
void Remember(trigger item){
    gv_index+=1;
    gv_list[gv_index]=item;
}
void Toggle(bool flag){
    if(gv_list[1]!=null){TriggerEnable(gv_list[1],flag);}
}
bool Update(bool test,bool run){
    ActorSend(libNtve_gf_ActorLastCreated(),libNtve_gf_SetFacing(15.0));
    return true;
}
bool Boot(bool test,bool run){
    if(!run){return true;}
    DialogCreate(10,20,c_anchorCenter,0,0,false);
    gv_root=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(gv_root,250,20,c_anchorTop,0,0,StringToText("Start"),Color(100,100,100),false,2.0);
    gv_item=DialogControlLastCreated();
    TriggerExecute(gt_update,true,false);
    return true;
}
void InitMap(){
    gt_update=TriggerCreate("Update");
    Remember(gt_update);
    gt_init=TriggerCreate("Boot");
    TriggerAddEventMapInit(gt_init);
}
"""
def linked(text,external=()):
    tree=index(text)
    assert not tree["errors"]
    facts=linked_widgets(tree["widgets"],set(external))
    return any(facts["widgetOwners"][row[0]][0]=="gv_item" for row in facts["rawControls"])

assert linked(source)
periodic="TriggerAddEventTimePeriodic"
signature=core[periodic]
metadata=dict(sdk=signature,editor97563=signature,sources=["natives.galaxy"],guiFlags=["Native","Event"])
assert dict(trigger_subscriptions({periodic:metadata},core))=={periodic:3}
for delta in (dict(editor97563=signature[:-1]),dict(sources=[]),dict(guiFlags=["Native"])):
    assert not list(trigger_subscriptions({periodic:{**metadata,**delta}},core))
for event, args in (
    ("TriggerAddEventMapInit",""),
    ("TriggerAddEventTimePeriodic",",0.2,c_timeGame"),
    ("TriggerAddEventTimeElapsed",",1.0,c_timeGame"),
    ("TriggerAddEventTimer",",null"),
):
    registered=source.replace("Remember(gt_update);", f"{event}(gt_update{args});")
    registered=registered.replace("ActorSend(", 'if(DataTableValueExists(true, "visible")) { UnitAbilityShow(EventUnitTargetUnit(),"Move",false); } ActorSend(')
    assert not linked(registered,["UnitAbilityShow"]),event
    counted=registered.replace("15.0","UnitBehaviorCount(null,UnitBehaviorGet(null,UnitBehaviorCountAll(null)))")
    assert linked(counted),event
    assert not linked(counted,["UnitBehaviorGet"]),event
    assert linked(registered),event
    assert not linked(registered,[event]),event
    assert not linked(registered.replace(event+"(gt_update",event+"(gt_update,0")),event
    assert not linked(registered.replace(event+"(gt_update","TriggerAddEventUnknown(gt_update")),event
    assert not linked(registered.replace("15.0","DialogControlLastCreated()")),event
for name in ("gv_list","Remember","TriggerEnable","Update","FixedToString","libNtve_gf_ActorMsg1"):
    assert not linked(source,[name]),name
for statement in ("TriggerExecute(gv_list[1],true,false);","TriggerDestroy(gv_list[1]);",
                  "Opaque(gv_list[1]);","gv_list[1]=null;"):
    assert not linked(source+"void Unexpected(){"+statement+"}"),statement
assert not linked(source.replace("gv_index+=1;","Opaque(item);"))
assert not linked(source.replace("15.0","DialogControlLastCreated()"))
print("PASS pure NativeLib chains and enable-only trigger arrays with shadow, mutation and dispatch exclusions")

from ums_scenario.analysis.object_registry import ObjectRegistry
from ui_batches import investigation_keys

def failure(text):
    facts=index(text)["widgets"]
    obj=ObjectRegistry.registered(facts,"")
    detail=obj.describe("Control","gv_item")
    assert detail["stage"]=="untyped-site"
    assert detail["cursor_failures"][0]["site"]==detail["untyped_sites"][0][0]
    return detail

missing=failure(source.replace("15.0","Opaque()"))
assert missing["cursor_failures"][0]["owner"]=="Update"
assert missing["cursor_failures"][0]["operation"]=="Opaque"
assert source.splitlines()[missing["cursor_failures"][0]["line"]-1].strip().startswith("ActorSend(")
multiline=source.replace("15.0", "\r\n    Opaque()\r\n")
assert failure(multiline)["cursor_failures"][0]["line"] == multiline.splitlines().index("    Opaque()")+1
assert missing["cursor_failures"][0]["reason"]=="unproven-expression"
for arg, reason, operation in (
    ("CameraInfoFromId()", "native-arity", "CameraInfoFromId"),
    ("DialogControlLastCreated()", "cursor-read", "DialogControlLastCreated"),
    ("libNtve_gf_FormatTipTitle()", "helper-arity", "libNtve_gf_FormatTipTitle"),
):
    issue=failure(source.replace("15.0",arg))["cursor_failures"][0]
    assert (issue["reason"],issue["operation"])==(reason,operation), issue
disabled=failure(source+"void Late(){TriggerDestroy(gv_list[1]);}")
assert disabled["cursor_failures"][0]["reason"]=="unresolved-dispatch"
assert disabled["cursor_failures"][0]["operation"]=="TriggerExecute"
items=[{"map":name,"field":"gv_item","stage":"untyped-site","evidence":disabled} for name in ("One","Two")]
group,=investigation_keys([{"kind":"Control","items":items}])
assert group["basis"]=="flow" and group["fields"]==2
print("PASS unresolved cursor report retains failure site and groups causes across maps")


# Multiple direct stores are safe only if all reads are enable/disable or null tests.
grid = source.replace("trigger[8] gv_list;", "trigger[8][4] gv_list;")
grid = grid[:grid.index("void Remember")] + grid[grid.index("void Toggle"):]
grid = grid.replace("gv_list[1]", "gv_list[1][2]").replace(
    "Remember(gt_update);", "gv_list[gv_index][2]=gt_update; gv_list[3][0]=gt_init; TriggerStop(gt_update);")
assert linked(grid)
for name in ("gv_list", "TriggerStop", "TriggerEnable"):
    assert not linked(grid, [name])
for unsafe in ("TriggerExecute(gv_list[1][2],true,false);", "Escape(gv_list[2]);",
               "gv_list[1][2]=null;", "TriggerDestroy(gv_list[3][0]);", "Escape(gv_list);"):
    assert not linked(grid+"void Leak(){"+unsafe+"}"), unsafe
assert not linked(grid.replace("TriggerStop(gt_update)", "TriggerDestroy(gt_update)"))

# Zero active instances, immediate disable and release preserve the set of
# possible callbacks. Destruction alone cannot certify this.
retire = """
void Retire(){
    if ((TriggerActiveCount(gt_update)==0)) {
        TriggerEnable(gt_update,false);
        TriggerDestroy(gt_update);
    }
}
"""
assert linked(source+retire)
alternate=retire.replace("    }","    } else { DoOtherWork(); }")
assert linked(source+alternate)
assert not linked(source+alternate.replace("DoOtherWork()","TriggerEnable(gt_update,true)"))
for op in ("TriggerEnable", "TriggerDestroy", "TriggerActiveCount"):
    assert not linked(source+retire,[op]),op
for malformed in ("==1","!=0","==2"):
    assert not linked(source+retire.replace("==0",malformed))
for changed in (retire.replace(",false",",true"),retire.replace("TriggerEnable(gt_update,false);",""),
                retire.replace("TriggerDestroy","Wait(1,c_timeGame);TriggerDestroy"),
                retire.replace("TriggerDestroy(gt_update)","TriggerDestroy(gt_init)"),
                retire+"void Escape(){TriggerDestroy(gt_update);}"):
    assert not linked(source+changed),changed
print("PASS guarded idle retirement, handler identity and unchecked releases")
