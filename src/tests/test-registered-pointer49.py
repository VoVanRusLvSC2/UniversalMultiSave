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


# A suspended while-loop publishes one button per generated dialog.
# An entered for-loop consumes LastCreated even on the final while exit.
staggered="""
const int count=2;
int[3] gv_windows;
int[3] gv_items;
void Build(){
    int slot;
    int x;
    const int limit=count;
    const int step=1;
    slot=0;
    while(slot<count){
        slot+=1;
        DialogCreate(500,500,c_anchorCenter,x,0,false);
        gv_windows[slot]=DialogLastCreated();
        DialogSetVisible(gv_windows[slot],PlayerGroupAll(),true);
        libNtve_gf_CreateDialogItemButton(gv_windows[slot],60,60,c_anchorLeft,1,1,StringToText(""),StringToText(""),"");
        gv_items[slot]=DialogControlLastCreated();
        DialogControlFadeTransparency(gv_items[slot],PlayerGroupAll(),0.0,100.0);
        if(x==100){x=0;}else{x+=10;}
        Wait(0.05,c_timeGame);
    }
    DialogCreate(400,400,c_anchorCenter,0,0,false);
    slot=1;
    for(;(step>=0 && slot<=limit) || (step<0 && slot>=limit);slot+=step){
        libNtve_gf_CreateDialogItemImage(DialogLastCreated(),60,60,c_anchorLeft,1,1,StringToText(""),"A",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    }
}
"""+loop[loop.index("trigger gt_Click;"):]

def indexed_panel(script):
    callbacks={}
    effects=isolated_effects(index(script)["widgets"],[],callbacks)
    state=SimpleNamespace(registered_effects=effects,registered_clicks=callbacks)
    parent="gv_windows[i0]"
    rows=[f"IndexedWidget48\t{path}\t{parent}\tlibNtve_gf_CreateDialogItemButton\t-",
          f"WidgetPreflight\tControl\t{path}\t{parent}",f"WidgetPreflight\tDialog\t{parent}\t-"]
    profiles=registered_profiles([(path,"Control",[("i0",3)])],state,{}, {path:(parent,),parent:("",)},
                                 {path},covered_operations,triggers,rows)
    describe(rows,profiles)
    return rows if path in profiles else []

rows=indexed_panel(staggered)
assert rows
verify(staggered)
for old,new in (("count=2","count=0"), ("const int count", "int count"),
                ("x+=10;", "x=DialogControlLastCreated();"),
                ("slot+=1;", "slot+=ReadSlot();"),
                ("slot=1;\n    for", "slot=DialogControlLastCreated();\n    for"),
                ("DialogCreate(400", "Read(DialogControlLastCreated());DialogCreate(400"),
                ("Wait(0.05","Wait(Unknown()")):
    assert old in staggered and not indexed_panel(staggered.replace(old,new)), old
for missing in range(3):
    original=rows
    rows=rows[:missing]+rows[missing+1:]
    try:
        verify(staggered)
    except ValueError:
        pass
    else:
        raise AssertionError("unproven indexed parent")
    rows=original
print("PASS suspended indexed panels require back edge, nonempty successor grid and stamped owners")

# Exercise a real editable include and the emitted per-slot readback.
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import permanent_triggers
src=staggered.replace("c_anchorCenter,x,", "c_anchorCenter,0,")
for ev in ("Click","MouseEnter","MouseExit"):
    src=src.replace("void Init"+ev+"()", "void gt_"+ev+"_Init()")
    src=src.replace("On"+ev, "gt_"+ev+"_Func")
src+="void Drop(int i){DialogDestroy(gv_windows[i]);}\nvoid InitTriggers(){gt_Click_Init();gt_MouseEnter_Init();gt_MouseExit_Init();}\nvoid InitMap(){InitTriggers();Build();}\n"
files={"ui":src}
state=scan_scripts(ET.fromstring("<TriggerData/>"),"",files)
state.external_triggers=permanent_triggers(src)
code,inventory=generate("",[],[],expanded=True,scripts=state)
from ums_scenario.verification.registered_controls import verify as verify_registered
assert "Supported\tControl\tgv_items[i0]\t" in inventory
def audit_panel(text):
    stream=list(tokens(text))
    ends=pairs(stream)
    verify_registered(stream,ends,inventory.splitlines())
    assert verify_click_routes(stream,ends,inventory.splitlines())==6
audit_panel(files["ui"]+code)
for old,new in (("UMSF49_Registered(k,gv_items[i0],gv_windows[i0]", "UMSF49_Registered(k,gv_items[i0],gv_windows[1]"),
                ("EventDialogControl()==gv_items[slot]", "EventDialogControl()==gv_items[1]")):
    text=files["ui"]+code
    assert old in text,old
    try:
        audit_panel(text.replace(old,new))
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS generated indexed control checks, parent and click operands")

# Exercise the generated slot recreation and original listener comparisons.
# The separate mod tests cover the underlying per-seat journal.
from widget_vm48 import widget_vm, install
from ums_scenario.templates import galaxy
from ums_scenario.presentation import binding_key
vm=widget_vm(code)
vm.eval("""
let gv_windows=[0,0,0],gv_items=[0,0,0],clicked=0;
const c_anchorLeft=1,EventDialogControl=()=>clicked;
const gt_Click="gt_Click",gt_MouseEnter="gt_MouseEnter",gt_MouseExit="gt_MouseExit";
const TriggerGetFunction=id=>id+"_Func";
function libNtve_gf_CreateDialogItemButton(parent){return libNtve_gf_CreateDialogItemImage(parent)}
""")
hud=files["ui"]
install(vm,hud[:hud.index("const int count")])
install(vm,galaxy("ObservedWidget"))
install(vm,code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
install(vm,code[code.index("void UMS_AutoPrepareFields"):code.index("void UMS_BindScenario")])
for event in ("Click","MouseEnter","MouseExit"):
    start=hud.index("bool gt_"+event+"_Func")
    install(vm,hud[start:hud.index("\n}",start)+2].replace("int slot=1;", "int slot=1;\n"))
vm.eval("""
for(let i=1;i<=2;i++){
    DialogCreate();
    gv_windows[i]=UMSL47_Claim("@window_"+i,false,UMSL47_DialogLastCreated());
    libNtve_gf_CreateDialogItemButton(gv_windows[i]);
    gv_items[i]=UMSL47_Claim("@button_"+i,true,UMSL47_DialogControlLastCreated());
}
UMS_AutoSave();
for(let pass=0;pass<100;pass++){
    const slot=1+pass%2,other=3-slot,retired=gv_items[slot],sibling=gv_items[other];
    UMSL47_DialogDestroy(gv_windows[slot]);
    UMS_AutoPrepareFields();
    if(errors.length || pictures.size!==2 || engine.size!==2 || gv_items[other]!==sibling ||
       pictures.get(gv_items[slot])!==gv_windows[slot])throw Error("wrong owner or sibling "+JSON.stringify(errors));
    for(const handler of [gt_Click_Func,gt_MouseEnter_Func,gt_MouseExit_Func]){
        clicked=retired;
        if(handler(false,true))throw Error("expired event accepted");
        clicked=gv_items[slot];
        if(!handler(false,true))throw Error("lost event");
    }
}
""".replace("@window",binding_key("gv_windows[i0]","Dialog")).replace("@button",binding_key(path,"Control")))
print("PASS 100 indexed panel recreations with click, enter and exit callbacks")
