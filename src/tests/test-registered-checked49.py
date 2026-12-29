"""Match registered checkbox families to their wildcard listener and resumed event."""
from types import SimpleNamespace
from ums_scenario.compiler.ui_candidates import registered
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.registered_effects import isolated_effects, registered_profiles
from ums_scenario.verification.graph_controls import covered_operations
from ums_scenario.verification.click_routes import verify_click_routes
from ums_scenario.verification.registered_controls import describe
from ums_scenario.parser.lexer import tokens, pairs

source="""
int gv_host;
int[3] gv_boxes;
trigger gt_pick;
bool Pick(bool c,bool a){
    int i=1;
    if(EventDialogControl()==gv_boxes[i]){return true;}
    return false;
}
void Build(){
    DialogCreate(500,500,c_anchorCenter,0,0,false);
    gv_host=DialogLastCreated();
    libNtve_gf_CreateDialogItemCheckBox(DialogLastCreated(),30,30,c_anchorLeft,1,1,StringToText(""),true);
    gv_boxes[1]=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemCheckBox(DialogLastCreated(),30,30,c_anchorLeft,1,35,StringToText(""),false);
    gv_boxes[2]=DialogControlLastCreated();
}
void InitMap(){
    gt_pick=TriggerCreate("Pick");
    TriggerAddEventDialogControl(gt_pick,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeChecked);
}
"""
cells=["gv_boxes[1]","gv_boxes[2]"]
def bind(code):
    facts=index(code)["widgets"]
    clicks={}
    state=SimpleNamespace(registered_effects=isolated_effects(facts,[],clicks),registered_clicks=clicks)
    report=[registered("gv_boxes[i0]","Control"),
            "VacantSlot48\tControl\tgv_boxes[i0]\ti0!=1 && i0!=2"]
    profiles=registered_profiles([(x,"Control",()) for x in cells],state,
        {"gv_host":("",),**{x:("gv_host",) for x in cells}}, {},set(cells),covered_operations,{"gt_pick":"Pick"},report)
    describe(report,profiles)
    return report

rows=bind(source)
assert rows[0].startswith("Supported"),rows
def verify(script):
    stream=list(tokens(script))
    assert verify_click_routes(stream,pairs(stream),rows)==2
verify(source)
for invalid in [source.replace("TypeChecked","TypeClick"),source.replace("c_playerAny","1"),
                source+"void Leak(){Escape(gv_boxes[2]);}"]:
    assert bind(invalid)[0].startswith("Partial")
worker=source.replace("int i=1;","return UMSW_Run8();} bool UMSW_Run8(){int i=1;"
    "uwParent=UMSW_Parent(gt_pick,uwSlot);"
    "uwEventDialogControl=uwDatacontrol1[uwSlot];"
    "uwEventDialogControl=EventDialogControl();"
    "uwDatacontrol1[uwSlot]=uwEventDialogControl;").replace("EventDialogControl()==","uwEventDialogControl==")
verify(worker)
for old in ("TypeChecked","gv_boxes[i]","uwDatacontrol1[uwSlot]=","UMSW_Parent(gt_pick","uwEventDialogControl=EventDialogControl()"):
    try:
        verify(worker.replace(old,"changed"))
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS registered checked family, listener identity, resumed event, and corruption")

# Free text may survive serialization, but cannot confer registration.
plain = ["Partial\tControl\tgv_boxes[i0]\tAST registered instances. Reconstruction routes: 2.",
         "VacantSlot48\tControl\tgv_boxes[i0]\ti0!=1 && i0!=2"]
describe(plain, {cell: ("c_triggerControlTypeCheckBox","gv_host","constructor") for cell in cells})
assert plain[0].startswith("Partial")
print("PASS a diagnostic string alone cannot establish registered ownership")
