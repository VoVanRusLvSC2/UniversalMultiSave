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

loop=source[:source.index("void Build")] + """
void Build(){
    int i;
    DialogCreate(500,500,c_anchorCenter,0,0,false);
    gv_host=DialogLastCreated();
    i=1;
    for(;i<=2;i+=1){
        libNtve_gf_CreateDialogItemButton(DialogLastCreated(),60,60,c_anchorLeft,1,i*70,StringToText(""),StringToText(""),"");
        gv_items[i]=DialogControlLastCreated();
    }
}
""" + source[source.index("trigger gt_Click;"):].replace(
    "if(EventDialogControl()==gv_items[1])","int slot=1; if(EventDialogControl()==gv_items[slot])")
clicks={}
effects=isolated_effects(index(loop)["widgets"],[],clicks)
state=SimpleNamespace(registered_effects=effects,registered_clicks=clicks)
assert not bind(triggers)
path="gv_items[i0]"
rows=["LoopRepair50\tControl\tgv_items[i0]\tgv_host\t1\t3"]
profiles=registered_profiles([(path,"Control",[])],state,{"gv_host":("",)}, {},{path},
    covered_operations,triggers,rows,loop_children={path:("gv_host",1,3,"")})
assert path in profiles,profiles
describe(rows,profiles)
verify(loop)
for bad in (loop.replace("[slot]","[2]"),loop.replace("TypeMouseExit","TypeClick")):
    try:
        verify(bad)
    except ValueError:
        continue
    raise AssertionError("altered loop listener")
rows.pop(0)
try:
    verify(loop)
except ValueError:
    pass
else:
    raise AssertionError("missing loop ownership")
print("PASS dynamic click and hover indices require a whole loop family and exact listeners")
