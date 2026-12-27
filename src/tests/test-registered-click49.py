"""An include-owned stock button needs its exact wildcard callback after load."""
from types import SimpleNamespace
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.registered_effects import isolated_effects, registered_profiles
from ums_scenario.verification.graph_controls import covered_operations
from ums_scenario.verification.click_routes import verify_click_routes
from ums_scenario.parser.lexer import tokens,pairs

source="""
int gv_host;
int gv_button;
trigger gt_pick;
bool Pick(bool c,bool a){
    if(EventDialogControl()==gv_button){return true;}
    return false;
}
void Build(){
    DialogCreate(500,500,c_anchorCenter,0,0,false);
    gv_host=DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),60,60,c_anchorLeft,1,1,StringToText(""),StringToText(""),"");
    gv_button=DialogControlLastCreated();
}
void InitMap(){
    gt_pick=TriggerCreate("Pick");
    TriggerAddEventDialogControl(gt_pick,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
}
"""
facts=index(source)["widgets"]
clicks={}
effects=isolated_effects(facts,[],clicks)
assert clicks and effects
assert not isolated_effects(facts,["Other(gv_button);"],{})
state=SimpleNamespace(registered_effects=effects,registered_clicks=clicks)
report=[]
def resolve(triggers):
    return registered_profiles([("gv_button","Control",())],state,
        {"gv_host":("",),"gv_button":("gv_host",)}, {},{"gv_button"},covered_operations,triggers,report)
assert not resolve({"gt_pick":"Other"})
assert not resolve({"gt_pick":"Pick","gt_other":"Pick"})
assert resolve({"gt_pick":"Pick"}) and len(report)==1
report.append("RegisteredControl49\tControl\tgv_button\tgv_host\tc_triggerControlTypeButton\tconstructor")
def verify(text):
    stream=list(tokens(text))
    verify_click_routes(stream,pairs(stream),report)
verify(source)
for old in ("EventDialogControl()", "c_invalidDialogControlId", '"Pick"', "==gv_button"):
    try:
        verify(source.replace(old,"changed"))
    except ValueError:
        continue
    raise AssertionError(old)
wrapped=source.replace("bool Pick(bool c,bool a){", """
bool Pick(bool c,bool a){
    if(UMSX_Held()){ return false; }
    return umsScriptBody_Pick(c,a);
}
bool umsScriptBody_Pick(bool c,bool a){
""")
verify(wrapped)
for bad in ("umsScriptBody_Pick(a,c)", "Other(c,a)", "false"):
    try:
        verify(wrapped.replace("umsScriptBody_Pick(c,a)",bad))
    except ValueError:
        continue
    raise AssertionError(bad)

# One comparison can serve multiple events. Each listener must be wildcard
# and survive the round trip, including callbacks wrapped by the installer.
pair = source.replace("trigger gt_pick;", "trigger gt_pick;\ntrigger gt_hover;").replace(
    "void Build()", """bool Hover(bool c,bool a){
    if(EventDialogControl()==gv_button){return true;}
    return false;
}
void Build()""").replace("void InitMap(){", """void InitMap(){
    gt_hover=TriggerCreate("Hover");
    TriggerAddEventDialogControl(gt_hover,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeMouseExit);
    TriggerAddEventDialogControl(gt_hover,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeMouseEnter);""")
from ums_scenario.verification.registered_controls import describe


def mixed(script, triggers):
    events = {}
    mapping = isolated_effects(index(script)["widgets"], [], events)
    state = SimpleNamespace(registered_effects=mapping, registered_clicks=events)
    rows = []
    profiles = registered_profiles([("gv_button","Control",())], state,
        {"gv_host":("",),"gv_button":("gv_host",)}, {}, {"gv_button"},
        covered_operations, triggers, rows)
    describe(rows, profiles)
    return rows


owners = {"gt_pick":"Pick", "gt_hover":"Hover"}
report = mixed(pair, owners)
assert sum(row.startswith("RegisteredPointer49\t") for row in report) == 2, report
assert sum("\tMouseEnter+MouseExit\tForward" in row for row in report) == 1
assert any("pointer:2:" in row for row in report)
verify(pair)
verify(pair.replace("TriggerAddEventDialogControl(", "UMSX_TriggerAddEventDialogControl("))
verify(pair.replace("bool Hover(bool c,bool a){", """bool Hover(bool c,bool a){
    if(UMSX_Held()){return false;}
    return umsScriptBody_Hover(c,a);
}
bool umsScriptBody_Hover(bool c,bool a){"""))
assert not mixed(pair, {"gt_pick":"Pick"})
assert not mixed(pair, dict(owners, gt_other="Hover"))
exit_line = next(line for line in pair.splitlines() if "TypeMouseExit" in line)
for bad in (pair.replace("TypeMouseExit","TypeMouseEnter"),
            pair.replace(exit_line,exit_line+"\n"+exit_line.replace("TypeMouseExit","TypeChecked")),
            pair.replace("gt_hover,c_playerAny","gt_hover,2"),
            pair.replace("gt_hover,c_playerAny,c_invalidDialogControlId","gt_hover,c_playerAny,gv_button")):
    assert not mixed(bad, owners)
    try:
        verify(bad)
    except ValueError:
        continue
    raise AssertionError("Invalid pointer subscription accepted")
for bad in (pair.replace(exit_line,""), pair.replace("==gv_button","==gv_host"),
            pair.replace("TypeClick","TypeMouseEnter")):
    try:
        verify(bad)
    except ValueError:
        continue
    raise AssertionError("Altered packed callback accepted")
print("PASS scalar multi-event wildcard subscriptions, installer wrappers and exact ownership")
