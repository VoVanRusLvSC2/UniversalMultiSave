"""Flow analysis never treats a possible cursor replacement as a must-write."""
from copy import deepcopy

from ums_scenario.analysis.cursor_flow import linked_widgets
from ums_scenario.analysis.registered_effects import isolated_effects
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
source="""
int gv_root;
int gv_item;
trigger gt_init;
void Work(int n){
  while(n>0) {
    if(n==3){break;}
    if(n==2){return;}
    n-=1;
    DialogControlCreate(gv_root,c_triggerControlTypeLabel);
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),false);
  }
  Wait(0.25,c_timeGame);
}
bool Boot(bool test,bool run){
  if(!run){return true;}
  DialogCreate(10,20,c_anchorCenter,0,0,false);
  gv_root=DialogLastCreated();
  libNtve_gf_CreateDialogItemLabel(gv_root,250,20,c_anchorTop,0,0,StringToText("Start"),Color(100,100,100),false,2.0);
  gv_item=DialogControlLastCreated();
  Work(5);
  return true;
}
void InitMap(){gt_init=TriggerCreate("Boot");TriggerAddEventMapInit(gt_init);}
"""


def facts(s):
    tree = index(s)
    assert not tree["errors"], (tree["errors"],s[-320:])
    return tree["widgets"]


def accepted(s):
    w = facts(s)
    return any(w["widgetOwners"][row[0]][0]=="gv_item" for row, _ in w["flowControls"])


# A cursor proof for one site cannot supply a missing owner at another site.
from ums_scenario.compiler.live_owners import guarded_children
foreign = source.replace("gv_root=DialogLastCreated();", "gv_root=DialogLastCreated(); Foreign();")
foreign = foreign.replace("Label(gv_root,", "Label(DialogLastCreated(),")
tree = index(foreign)
facts_before = deepcopy(tree["widgets"])
site = facts_before["flowControls"][0][0][0]
assert facts_before["widgetOwners"][site][2] == "?"
assert not linked_widgets(facts_before, set())["rawControls"]

def guarded(facts, external=(), stop=0):
    owners, kinds, report = {}, {}, []
    guarded_children(dict(tree, widgets=facts), {"gv_item":"Control","gv_root":"Dialog"}, {},
                     {"gv_root":"Build();"}, {"gv_root":("Build();",1,stop)}, owners,
                     kinds, report, foreign, external)
    return owners, kinds, report

owners, kinds, log = guarded(facts_before)
assert owners == {"gv_item":"gv_root"} and kinds == {"gv_item":"c_triggerControlTypeLabel"}
assert log == ["SplitChild48\tControl\tgv_item\tgv_root", "CursorGuard49\tControl\tgv_item\tgv_root"]
for name in ("gv_item","gv_root","Boot","Work"):
    assert not guarded(facts_before,{name})[0]
for key in ("cursorRequirements","cursorCandidates","flowControls"):
    assert not guarded(dict(facts_before, **{key:[]}))[0]
assert not guarded(facts_before, stop=len(foreign))[0]
assert facts_before == tree["widgets"]
assert not linked_widgets(facts_before, set(), guarded={"gv_else"})["rawControls"]

w = facts(source)
assert accepted(source)
assert w["flowControls"][0][1] == ["Boot", "Work"]
assert "gv_item" in isolated_effects(w, [])
assert "gv_item" not in isolated_effects(w, ["Other(Work);"])
snapshot = deepcopy(w)
assert linked_widgets(w, set())["rawControls"] == [w["flowControls"][0][0]]
for symbol in ["Work", "Boot", "gv_item"]:
    assert not linked_widgets(w, {symbol})["rawControls"]
assert w == snapshot
for damaged in ("duplicate", "omitted", "unknown"):
    branch = deepcopy(w)
    if damaged=="duplicate":
        branch["flowControls"] *= 2
    if damaged=="omitted":
        branch["widgetOwners"].append(w["widgetOwners"][0])
    if damaged=="unknown":
        branch["widgetOwners"][0][-1]="?"
    assert not linked_widgets(branch,set())["rawControls"]

code, report = generate(source, [], [], expanded=True)
assert "Supported\tControl\tgv_item\tBuilder stock control." in report
assert "ChildPresence48\tControl\tgv_item\tgv_root" in report
assert "Work(5)" not in code
for old, bad in [
    ("n>0", "DialogControlLastCreated()>0"),
    ("n-=1;", "n=DialogControlLastCreated();"),
    ("n-=1;", "n=Unknown(n);"),
    ("n-=1;", "Work(n);"),
    ("n-=1;", "if(n==1){n=DialogControlLastCreated();}"),
    ("DialogControlCreate(gv_root,", "DialogControlCreate(DialogControlLastCreated(),"),
    ("Wait(0.25,c_timeGame);", "Wait(0.25,c_timeGame); n=DialogControlLastCreated();"),
    ("Work(5);", "Work(5); run=DialogControlLastCreated()>0;"),
    ("Work(5);", "Work(DialogControlLastCreated());"),
    ("Work(5);", "Work(5); return DialogControlLastCreated()>0;"),
    ("Work(5);", "Work(5); if(run){Unknown();}"),
    ("Work(5);", "Work(5); for(;run;Unknown()){continue;}"),
]:
    assert old in source
    assert not accepted(source.replace(old,bad)), bad
print("PASS cursor analysis checks zero trips, early exit, nested operands, recursion, and helper dependencies")

# The callback's own creation cannot kill the caller's cursor.
lazy = """trigger gt_work=null;
bool DoWork(bool test,bool run){Work(3);return true;}
void Dispatch(){
    if(gt_work==null){gt_work=TriggerCreate("DoWork");}
    TriggerExecute(gt_work,false,false);
}
"""
nested = source.replace("bool Boot",lazy+"bool Boot").replace("Work(5);","Dispatch();")
assert accepted(nested)
names=facts(nested)["flowControls"][0][1]
assert set(names)=={"Boot","Dispatch","DoWork","gt_work","Work","TriggerExecute"}, names
assert not linked_widgets(facts(nested), {"TriggerExecute"})["rawControls"]
for old,bad in [
    ("Dispatch();", "Dispatch(); Other(DialogControlLastCreated());"),
    ("Work(3);", "Work(3);return DialogControlLastCreated()>0;"),
    ("trigger gt_work=null;", "trigger gt_work=TriggerCreate(\"Other\");"),
    ("TriggerExecute(gt_work", "gt_work=TriggerCreate(\"Other\");TriggerExecute(gt_work"),
    ("TriggerExecute(gt_work", "Borrow(gt_work);TriggerExecute(gt_work"),
    ("TriggerExecute(gt_work", "TriggerExecute(gt_init,true,true);TriggerExecute(gt_work"),
]:
    assert old in nested
    assert not accepted(nested.replace(old,bad)), bad
assert not accepted(nested+"void Shadow(){trigger gt_work;}")
print("PASS lazy trigger identity, reachable callback reads and non-dominating dispatch")

# Return to every direct caller. Any unknown reference to the helper fails.
marker="  libNtve_gf_CreateDialogItemLabel"
begin=source.index(marker)
end=source.index("  return true;",begin)
wrapped=source.replace(source[begin:end],"  Publish();\n")
wrapped=wrapped.replace("bool Boot","void Publish(){"+source[begin:end]+"}\nbool Boot")
assert accepted(wrapped)
assert not accepted(wrapped+"void Reuse(){Publish();Unknown(DialogControlLastCreated());}")
assert not accepted(wrapped+'void Install(){TriggerCreate("Publish");}')
assert not accepted(wrapped.replace("Publish();","Publish();if(run){Unknown();}"))
print("PASS callers cannot borrow a returned cursor or export a helper")

# Every signature contract must match the bundled SDK. Otherwise a typo in
# a return type silently drops reachable controls from the ownership proof.
import json
from ums_scenario.catalog import dialog_effects
from ums_scenario.frontend.recovery_ast import _signatures

class Lookups(dict):
    def get(self, name, default=None):
        self.seen.add(name)
        return super().get(name, default)

core = Lookups(json.loads(_signatures())["core"])
for key, lookup in vars(dialog_effects).items():
    if not key.endswith("_arities"):
        continue
    core.seen = set()
    actual = dict(lookup(core))
    assert core.seen == actual.keys(), (key, core.seen - actual.keys())
    for name in actual:
        assert actual[name] == len(core[name])-1
        assert name not in dict(lookup({**core, name: ["unknown", *core[name][1:]]}))
print("PASS all dialog cursor contracts match their SDK arguments and return types")

tail = """
BankLoad("prefs",1);
if (BankKeyExists(BankLastCreated(),"a","b")) {
    BankValueSetFromFixed(BankLastCreated(),"a","b",GameGetMissionTime());
    BankSave(BankLastCreated());
}
UIClearMessages(PlayerGroupAll(),1);
BankOptionSet(BankLastCreated(),1,true);
BankSectionRemove(BankLastCreated(),"temp");
DataTableSetBool(true,"flag",true);
UISetFrameVisible(PlayerGroupAll(),1,true);
VisExploreArea(1,RegionEntireMap(),true,false);
PlayerSetLighting(1,"day",0.0);
"""
bank = source.replace("Work(5);",tail+"Work(5);")
assert accepted(bank)
assert accepted(bank.replace('BankLoad("prefs",1);','BankWait(BankLastCreated());'))
adapter, desc = generate(bank, [], [], expanded=True)
assert "Supported\tControl\tgv_item\tBuilder stock control." in desc
assert 'BankLoad("prefs"' not in adapter and "BankSave(BankLastCreated())" not in adapter
for wrong in ('BankLoad("a");', 'BankLoad("a",DialogControlLastCreated());',
              'BankValueGetAsInt(BankLastCreated(),"a",Unresolved());',
              'BankWait(Lookup(DialogControlLastCreated()));', 'BankMystery("a",1);'):
    assert not accepted(bank.replace('BankLoad("prefs",1);',wrong)),wrong
assert not accepted('bank BankLoad(string a,int b){Borrow(DialogControlLastCreated());return null;}'+bank)
print("PASS bank operations do not consume the control cursor and never run during reconstruction")


# Reading the implicit cursor after a native hookup no longer observes
# the preceding control. Arguments and a conditional hookup can still do so.
def boundary(action):
    return source.replace("Work(5);",action+
                          " DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);")

panel='DialogControlHookupStandard(c_triggerControlTypePanel, "$Template");'
child='DialogControlCreateInPanel(gv_root,c_triggerControlTypeImage);'
for action in (panel,child):
    test=boundary(action)
    assert accepted(test)
    native=action.partition("(")[0]
    assert not linked_widgets(facts(test),{native})["rawControls"]
    adapter, rows = generate(test, [], [], expanded=True)
    assert "Supported\tControl\tgv_item\tBuilder stock control." in rows
    assert "ChildPresence48\tControl\tgv_item\tgv_root" in rows
    assert action not in adapter
    assert not accepted(boundary("if(test){"+action+"}"))
for bad in (panel.replace('"$Template"','""'),panel.replace('"$Template"','gv_path'),
            panel.replace('"$Template"','Build()'),panel.replace("TypePanel","TypeUnknown"),
            child.replace("gv_root","DialogControlLastCreated()"),
            child.replace("gv_root","Lookup()"),child.replace("TypeImage","TypeMovie")):
    assert not accepted(boundary(bad)),bad
assert not accepted("const int c_triggerControlTypePanel=5;"+boundary(panel))
assert not accepted("int DialogControlHookupStandard(int i,string s){return i;}"+boundary(panel))
print("PASS implicit cursor ownership after fixed native panel and child boundaries")

# Destruction ends an object lifetime but does not publish a new control.
# This test concerns only cursor observation, never replay of the action.
for action in ("DialogDestroy(DialogLastCreated());", "if(RegionContainsPoint(RegionEntireMap(),PointFromId(1))){ DialogDestroy(gv_root); }"):
    entered = source.replace("Work(5);", "Work(5); "+action)
    assert accepted(entered), action
    for native in ("DialogDestroy", "RegionContainsPoint"):
        if native in action:
            assert not linked_widgets(facts(entered), {native})["rawControls"]
    assert not accepted(boundary(action))
    assert not accepted(entered.replace("DialogDestroy(gv_root)", "DialogDestroy(DialogControlLastCreated())")
                        .replace("DialogDestroy(DialogLastCreated())","DialogDestroy(DialogControlLastCreated())"))
assert not accepted("void DialogDestroy(int id) { DialogControlLastCreated(); }"+entered)
print("PASS cursor analysis checks destroy operands, shadowing and subsequent reads")
