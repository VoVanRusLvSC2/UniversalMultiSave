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
