"""Match registered button families to their wildcard listener and mouse events."""
from types import SimpleNamespace
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.registered_effects import isolated_effects, registered_profiles
from ums_scenario.verification.graph_controls import covered_operations
from ums_scenario.verification.click_routes import verify_click_routes
from ums_scenario.verification.registered_controls import describe
from ums_scenario.parser.lexer import tokens, pairs

source="""
int gv_host;
int[3] gv_items;
void Build(){
    DialogCreate(500,500,c_anchorCenter,0,0,false);
    gv_host=DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),60,60,c_anchorLeft,1,1,StringToText(""),StringToText(""),"");
    gv_items[1]=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),60,60,c_anchorLeft,1,70,StringToText(""),StringToText(""),"");
    gv_items[2]=DialogControlLastCreated();
}
"""
triggers={}
for event in ("Click","MouseEnter","MouseExit"):
    triggers["gt_"+event]="On"+event
    source+="""
trigger gt_EV;
bool OnEV(bool c,bool a){
    if(EventDialogControl()==gv_items[1]){return true;}
    if(gv_items[2]==EventDialogControl()){return true;}
    return false;
}
void InitEV(){
    gt_EV=TriggerCreate("OnEV");
    TriggerAddEventDialogControl(gt_EV,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeEV);
}
""".replace("EV",event)
facts=index(source)["widgets"]
clicks={}
effects=isolated_effects(facts,[],clicks)
state=SimpleNamespace(registered_effects=effects,registered_clicks=clicks)
cells=["gv_items[1]","gv_items[2]"]
def bind(owners):
    rows=[]
    profiles=registered_profiles([(x,"Control",()) for x in cells],state,
        {"gv_host":("",),**{x:("gv_host",) for x in cells}}, {},set(cells),covered_operations,owners,rows)
    describe(rows,profiles)
    return rows

assert not bind({"gt_Click":"OnClick"})
rows=bind(triggers)
def verify(script):
    stream=list(tokens(script))
    assert verify_click_routes(stream,pairs(stream),rows)==6
verify(source)
for old,new in (("TypeMouseExit","TypeMouseEnter"),("TypeClick","TypeChecked"),
                ("gv_items[2]==","gv_items[1]=="),("c_playerAny","1"),('"OnClick"','"Other"')):
    try:
        verify(source.replace(old,new,1))
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS registered pointer families, enter, exit, click, reversed operand and owner checks")
