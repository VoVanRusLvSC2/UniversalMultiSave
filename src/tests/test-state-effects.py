"""Recovery cross-file purchase dependencies, indirect targets and recursive closure."""
from ums_scenario.frontend.recovery_ast import analyze_project
from ums_scenario.catalog.capabilities import audit
from ums_scenario.analysis.state_effects import dependency_graph

project = {
    "MapScript.galaxy": """
include "Shop"
trigger shop;
void Register() {
    shop=TriggerCreate("Purchase");
    TriggerAddEventMapInit(shop);
}
void Purchase() {
    int who=EventPlayer();
    if (PlayerGetPropertyInt(who, 0)>0) { Buy(who); }
}
void Action(int p);
funcref<Action> fn;
void Dispatch() {
    fn=Buy;
    fn(1);
}
""",
    "Shop.galaxy": """
struct Entry { int level; };
Entry[3] slots;
void Buy(int p) {
    slots[p].level += 1;
    PlayerModifyPropertyInt(p,c_playerPropMinerals,c_playerPropOperSubtract,200);
    TechTreeUpgradeAddLevel(6,"Infantry",1);
    TechTreeBehaviorAllow(p,"Shield",false);
    TechTreeSpecificRequirementEnable(p,"Power",true);
    TechTreeSetProduceCap(p,"Marine",0,3);
    TechTreeRequirementsEnable(p,true);
    TechTreeRestrictionsEnable(p,false);
    DialogControlSetEnabled(101,PlayerGroupSingle(p),false);
    DialogControlSetEnabled(102,PlayerGroupSingle(p),true);
    if (false) { Purchase(); }
}
void Later(int p) { Wait(1.0, c_timeGame); }
""",
}
report = audit(project)
trees = analyze_project(project)
graph = dependency_graph(project, trees, report["catalog"])
assert not graph["parseErrors"], graph["parseErrors"]
# Synthetic type facts in real maps have no corresponding Recovery node.
from copy import deepcopy
synthetic = deepcopy(trees)
synthetic["MapScript.galaxy"]["semantic"]["types"].append([None, "integer"])
assert dependency_graph(project, synthetic, report["catalog"]) == graph
rows = {r["name"]: r for r in graph["functions"].values()}
buy = rows["Buy"]
expected = {"Control.Enabled","Upgrade.Level","Player.c_playerPropMinerals","variable slots[p].level"}
expected.update({"Production.Cap","Behavior.Allowed","Requirement.Enabled","Player.Requirements","Player.Restrictions"})
for name in ("Purchase","Buy","Dispatch"):
    assert expected.issubset(rows[name]["consequences"]),rows[name]
trigger = graph["triggers"][0]
assert trigger["handle"] == "shop" and trigger["events"][0]["name"] == "TriggerAddEventMapInit"
assert expected.issubset(trigger["consequences"]) and not trigger["uncertain"]
extra = dict(project)
extra["MapScript.galaxy"] += 'trigger dispatch; void Bind() { dispatch=TriggerCreate("Dispatch"); }'
extra["Shop.galaxy"] += "void Late() { TriggerAddEventMapInit(dispatch); }"
late = dependency_graph(extra, analyze_project(extra), report["catalog"])
dispatch = next(t for t in late["triggers"] if t["handle"] == "dispatch")
assert dispatch["uncertain"] and dispatch["events"][0]["file"] == "Shop.galaxy"
assert rows["Dispatch"]["uncertain"] and not rows["Purchase"]["uncertain"]
assert not rows["Purchase"]["mayWait"]
assert rows["Dispatch"]["mayWait"]
assert rows["Dispatch"]["actions"][0]["uncertainty"].startswith("indirect")
controls = [a for a in buy["actions"] if a.get("property")=="Control.Enabled"]
assert [a["arguments"][0] for a in controls]==["101","102"]
assert controls[0]["evidence"]["readback"]=="DialogControlIsEnabled"
assert controls[0]["evidence"]["verified"] is None
assert len(report["signatureDifferences"])==10
assert sum(d["reason"]=="return type" for d in report["signatureDifferences"])==8
print("PASS AST state dependencies across libraries, fields, nested calls, cycles, function references and evidence")

from types import SimpleNamespace
from ums_scenario.rewind import objective_pings

def markers(seconds):
    code = f"""
    libNtve_gf_CreatePingFacingAngle(PlayerGroupAll(), "Beacon", UnitGetPosition(NextUnit()), Color(0,0,0), {seconds}, 270.0);
    gv_marker = PingLastCreated();
    PingDestroy(gv_marker);
    """
    return objective_pings(code, SimpleNamespace(capture=[],restore=[]))

for duration in ("0.0","524287.0"):
    code, fields = markers(duration)
    assert fields==["gv_marker"] and "NextUnit" not in code
    assert "UMS_LoadPoint" in code and "UMS_PingState" in code and "PingDestroy(gv_marker)" in code
assert markers("15.0")==("",[])
print("PASS persistent angle markers use saved coordinates and never replay target calls")

from ums_scenario.compiler.entry import entry_bridge, event_values
from ums_scenario.waits import wait_worker
worker,n,widths = wait_worker("gt_Spawn", """
    unit lv_source;
    int lv_amount;
    // Variable Initialization
    lv_source = UnitFromId(275);
    lv_amount = Compute(Next(), 1);
    // Actions
    if (!runActions) { return true; }
    Wait(1.0, c_timeGame);
    Apply(lv_source,lv_amount,EventUnitDamageAmount(),EventUnitDamageSourceUnit());
    return true;
""", 18)
worker, invoke = entry_bridge(worker,18)
assert invoke == "uwEntry18=lv_source; uwEntry18_1=lv_amount; UMSW_Run18();", invoke
assert widths["unit"] == 2 and widths["int"] == 1 and widths["fixed"] == 1
assert "Next()" not in worker and "UnitFromId" not in worker and worker.count("EventUnitDamageAmount()")==1
actions, events = event_values('Use(EventChatMessage(false),EventChatMessage(true),"EventUnit()");')
assert len(events)==2 and '"EventUnit()"' in actions
try:
    event_values("Use(EventChatMessage(Next()));")
except ValueError:
    pass
else:
    raise AssertionError("event argument side effect would execute early")
print("PASS multiple prologue expressions, unit and damage event frames, constant chat response arguments")

scalar_marker="""int customBeacon;
void Place() {
    libNtve_gf_CreatePingFacingAngle(
        PlayerGroupAll ( ), "Beacon", UnitGetPosition(NextUnit()),
        Color(0,0,0), 0.0, 270.0);
    // setter does not change the last-created slot
    PingSetUnit(PingLastCreated(),EventUnit());
    customBeacon = PingLastCreated();
}
"""
def named_ping(text):
    return objective_pings(text,SimpleNamespace(capture=[],restore=[]))[1]
assert named_ping(scalar_marker)==["customBeacon"]
for invalid in [scalar_marker.replace("PingSetUnit","DoWork"),
                scalar_marker+"void Reset(){customBeacon=Unrelated();}",
                scalar_marker+"void Shadow(int customBeacon){}",
                scalar_marker.replace("0.0, 270.0","9.0, 270.0"),
                scalar_marker.replace("PingSetUnit","if(true) PingSetUnit")]:
    assert not named_ping(invalid)
assert not named_ping(scalar_marker.replace("customBeacon","gv_beacon").replace("PlayerGroupAll ( )","PlayerGroupAll()")+"void Reset(){gv_beacon=Other();}")
print("PASS AST multiline permanent pings, shadowing, intervening actions and conflicting writes")

catalog_project = {"Shop.galaxy": """
void Purchase() {
    CatalogLinkReplace(2, 3, "A", "B");
    CatalogFieldValueSet(3, "A", "Speed", 2, "0");
    CatalogReferenceSet("Unit,A,LifeMax", 2, "90");
}
"""}
catalog_graph = dependency_graph(catalog_project, analyze_project(catalog_project), report["catalog"])
actions = next(iter(catalog_graph["functions"].values()))["actions"]
assert [a["property"] for a in actions]==["Catalog.Link","Catalog.Field","Catalog.Reference"]
assert [a["evidence"]["readback"] for a in actions]==["CatalogLinkReplacement","CatalogFieldValueGet","CatalogReferenceGet"]
shadow = {"MapScript.galaxy": """
int counter;
void CatalogLinkReplace(int a,int b,string c,string d) {counter+=1;}
void Buy(){CatalogLinkReplace(2,3,"A","B");}
"""}
graph = dependency_graph(shadow, analyze_project(shadow), report["catalog"])
local = next(r for r in graph["functions"].values() if r["name"]=="Buy")["actions"][0]
assert local["effect"]=="Local" and "property" not in local
assert local["evidence"]["readback"] is None and local["evidence"]["strategy"] is None
print("PASS catalog properties identify native readbacks and exclude shadowed SDK names")

nested_marker="""struct Mission { int[3] indicators; };
Mission[2] gv_objective;
void Begin(){
    libNtve_gf_CreatePingFacingAngle(
        PlayerGroupAll(),"Beacon",Where(),Tint(),0.0,90.0);
    gv_objective[1].indicators[2]=PingLastCreated();
}
"""
assert named_ping(nested_marker)==["gv_objective[1].indicators[2]"]
for bad in (nested_marker.replace("[1]", "[2]"),nested_marker.replace("[1]", "[Pick()]"),
            nested_marker.replace("indicators[2]", "indicators[3]"),
            nested_marker+"void Alias(){gv_objective[1].indicators[2]=Other();}",
            nested_marker+"void Alias(int i){gv_objective[i].indicators[2]=Other();}",
            nested_marker+"void Reset(Mission m){gv_objective[1]=m;}",
            nested_marker+"int PingLastCreated(){return 1;}",
            nested_marker+"void Shadow(int gv_objective){}"):
    assert not named_ping(bad),bad
print("PASS AST nested marker cells require typed dimensions, unique writers and unshadowed creators")

dispatch_project={"init":"""
trigger worker;
void Register(){worker=TriggerCreate("Worker");}
void Launch(){TriggerExecute(worker,false,false);}
void Join(){TriggerExecute(worker,false,true);}
void Both(){TriggerExecute(worker,false,false);TriggerExecute(worker,false,true);}
void Dynamic(trigger t){TriggerExecute(t,false,true);}
""","lib":"""
bool Worker(bool test,bool run){
    Wait(1.0,c_timeGame);
    TechTreeUpgradeAddLevel(1,"U",1);
    return true;
}
"""}
dispatch_graph=dependency_graph(dispatch_project,analyze_project(dispatch_project),report["catalog"])
actions={row["name"]:row for row in dispatch_graph["functions"].values()}
for fn in ("Launch","Join","Both"):
    assert "Upgrade.Level" in actions[fn]["consequences"],actions[fn]
    assert actions[fn]["uncertain"]
    assert actions[fn]["mayWait"]==(fn!="Launch"),actions[fn]
assert not actions["Dynamic"]["actions"][0]["dispatch"]["candidates"]
assert actions["Dynamic"]["uncertain"]
print("PASS cross-file trigger dispatch propagates upgrade effects and distinguishes a background wait from a join")

# Creation under a panel and a scoped clear have distinct effects. Report
# both across helper calls without claiming a verified reconstruction.
panels = {"Panels.galaxy": """
void Rebuild(int dialog, int panel) {
    DialogControlDestroyAll(dialog);
    DialogControlCreateInPanel(panel, 1);
    DialogControlCreateInPanelFromTemplate(panel, 2, "Label");
}
void Run() { Rebuild(3, 5); }
"""}
panel_graph = dependency_graph(panels, analyze_project(panels), audit(panels)["catalog"])
expected_panel = {"Destroy DialogControlDestroyAll", "Create DialogControlCreateInPanel",
                  "Create DialogControlCreateInPanelFromTemplate"}
assert len(panel_graph["functions"]) == 2
for row in panel_graph["functions"].values():
    assert expected_panel.issubset(row["consequences"]), row
print("PASS panel construction and scoped child retirement propagate through the call graph")
