"""Only a closed, library-private trigger can take over a UI cursor."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.registered_effects import isolated_effects

src = """
trigger next;
int gv_panel;
int[4] gv_images;
void init(){
    next=TriggerCreate("Tick");
}
bool Start(bool testConds,bool runActions){
    DialogCreate(320,180,c_anchorCenter,0,0,true);
    gv_panel=DialogLastCreated();
    libNtve_gf_CreateDialogItemImage(gv_panel,32,32,c_anchorCenter,0,0,StringToText(""),"x",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_images[3]=DialogControlLastCreated();
    DialogControlFadeTransparency(gv_images[1],PlayerGroupAll(),0.1,50.0);
    TriggerEnable(next,true);
    TriggerExecute(next,true,false);
    return true;
}
bool Tick(bool testConds,bool runActions){
    if(!runActions){return true;}
    libNtve_gf_CreateDialogItemLabel(gv_panel,20,20,c_anchorCenter,0,0,StringToText(""),Color(100,100,100),false,2.0);
    return true;
}
"""
def facts(source):
    tree=index(source)
    assert not tree["errors"]
    return tree["widgets"]

proof=facts(src)
from ums_scenario.analysis.cursor_flow import linked_widgets
from ums_scenario.fields import generate

scalar=src.replace("int[4] gv_images","int gv_image").replace("gv_images[3]","gv_image").replace("gv_images[1]","gv_image")
dispatch=facts(scalar)
assert dispatch["dispatchControls"] and not dispatch["rawControls"]
def linked(data,external=(),parent="gv_panel"):
    return linked_widgets(data,set(external),children={"gv_image":parent})["rawControls"]
assert linked(dispatch)==[dispatch["dispatchControls"][0][0]]
assert not linked(dispatch,["next"]) and not linked(dispatch,["Tick"])
assert not linked(dispatch,parent="unrelated")
assert not linked(dict(dispatch,widgetOwners=dispatch["widgetOwners"]+[["gv_image","Control","gv_panel"]]))
assert not linked(dict(dispatch,flowControls=dispatch["dispatchControls"]))
assert not dispatch["rawControls"] and not dispatch["flowControls"]
assert "BuilderControl49\tControl\tgv_image\tgv_panel\tc_triggerControlTypeImage\tChild" in generate(scalar,(),(),expanded=True)[1]
foreign=scalar.replace("TriggerExecute(next", "Escape(DialogControlLastCreated());TriggerExecute(next")
assert "BuilderControl49\tControl\tgv_image\t" not in generate(foreign,(),(),expanded=True)[1]
print("PASS direct child dispatch requires one parent, closed callbacks, complete writes and no duplicate proofs")
implicit_source=scalar.replace("CreateDialogItemImage(gv_panel,", "CreateDialogItemImage(DialogLastCreated(),")
implicit=facts(implicit_source)
assert implicit["dispatchParents"] and linked(implicit)==[implicit["dispatchControls"][0][0]]
assert not linked(implicit,parent="foreign") and not linked(implicit,["Tick"])
assert not linked(dict(implicit,dispatchParents=implicit["dispatchParents"]*2))
assert not linked(dict(implicit,widgetOwners=implicit["widgetOwners"]+[["other","Dialog",implicit["widgetOwners"][implicit["dispatchParents"][0][0]][2]]]))
assert "BuilderControl49\tControl\tgv_image\tgv_panel\tc_triggerControlTypeImage\tChild" in generate(implicit_source,(),(),expanded=True)[1]
for bad in [
    implicit_source.replace("gv_panel=DialogLastCreated();","gv_panel=DialogLastCreated();DialogCreate(100,50,c_anchorTop,0,0,true);"),
    implicit_source.replace("int gv_panel;","int gv_panel; int other;").replace("gv_panel=DialogLastCreated();","gv_panel=DialogLastCreated(); other=DialogLastCreated();"),
    implicit_source.replace("gv_panel=DialogLastCreated();","gv_panel=DialogLastCreated(); gv_panel=99;"),
    implicit_source.replace("gv_panel=DialogLastCreated();","").replace("gv_image=DialogControlLastCreated();","gv_image=DialogControlLastCreated(); gv_panel=DialogLastCreated();"),
]:
    assert not linked(facts(bad)),bad
print("PASS implicit dialog cursor requires an earlier unique publication from the same allocation")
assert len(proof["dispatchControls"])==1, proof["dispatchControls"]
assert "gv_images[]" in isolated_effects(proof,[])
assert "gv_images[]" not in isolated_effects(proof,["TriggerEnable(next,false);"])
assert "gv_images[]" not in isolated_effects(proof,["Tick(false,true);"])
for altered in (
    src.replace("if(!runActions)", "int id=DialogControlLastCreated(); if(!runActions)"),
    src.replace("next=TriggerCreate", "next=null; next=TriggerCreate"),
    src.replace("TriggerEnable(next,true);","Escape(next);"),
    src.replace("TriggerExecute(next", "Escape(DialogControlLastCreated()); TriggerExecute(next"),
    src.replace("if(!runActions)", "Unknown(); if(!runActions)"),
    src.replace("Label(gv_panel,20","Label(DialogControlLastCreated(),20"),
    src.replace("Tick(bool testConds", "Missing(bool testConds"),
):
    assert not facts(altered)["dispatchControls"], altered
print("PASS private cursor dispatch, foreign writes, callback and argument escapes")

chain=src.replace("int[4] gv_images;","int gv_images; trigger move;").replace("gv_images[3]","gv_images")
chain=chain.replace("next=TriggerCreate", 'move=TriggerCreate("Slide");next=TriggerCreate')
chain=chain.replace("TriggerEnable(next,true);", """
    libNtve_gf_SetDialogItemRotation(gv_images,180,PlayerGroupAll());
    DialogSetPosition(gv_panel,c_anchorTop,0,-80);
    TriggerExecute(move,true,false);
    Wait(0.5,c_timeGame);
""").replace("gv_images[1]","gv_images")
chain+="""
bool Slide(bool test,bool run){
    int i;
    if(!run){return true;}
    for(i=0;i<5;i+=1){
        DialogSetPosition(gv_panel,c_anchorTop,0,i);
        Wait(0.01,c_timeGame);
    }
    DialogControlCreate(gv_panel,c_triggerControlTypeLabel);
    return true;
}
"""
assert "gv_images" in isolated_effects(facts(chain),[])
for symbol in ("move","Slide","next","Tick"):
    assert "gv_images" not in isolated_effects(facts(chain),[symbol])
for before,after in (("180,PlayerGroupAll()","DialogControlLastCreated(),PlayerGroupAll()"),
                     ("0,i);","0,DialogControlLastCreated());"),
                     ("0.01,c_timeGame","Unknown(),c_timeGame"),
                     ("0.5,c_timeGame","DialogControlLastCreated(),c_timeGame"),
                     ("TriggerExecute(next","Unknown();TriggerExecute(next"),
                     ("move=TriggerCreate","move=null;move=TriggerCreate")):
    assert before in chain and not facts(chain.replace(before,after))["dispatchControls"],before
assert not facts(chain.replace("bool Start","void Start").replace(
    "TriggerExecute(next,true,false);\n    return true;", "TriggerExecute(next,true,false);"))["dispatchControls"]
assert not facts(chain+"void Shadow(){trigger move;}")["dispatchControls"]
print("PASS chained UI workers check every cursor boundary and foreign trigger reference")

# Inspection alone must never promote a field. Both constructor sites,
# rotation write and the generated readback must survive the include pass.
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.registered_controls import verify

def compile_pair(program):
    twin=program[program.index("bool Start"):program.index("bool Tick")]
    source=program+twin.replace("bool Start","bool Replay")+"void Drop(){DialogDestroy(gv_panel);}"
    state=scan_scripts(ET.fromstring("<TriggerData/>"),"",{"menu":source})
    return generate("",[],[],expanded=True,scripts=state)

pair=chain.replace("    DialogControlFadeTransparency(gv_images,PlayerGroupAll(),0.1,50.0);","")
script,report=compile_pair(pair)
assert "RegisteredControl49\tControl\tgv_images" in report,report
assert "Supported\tControl\tgv_images" in report
stream=list(tokens(script))
verify(stream,pairs(stream),report.splitlines())
assert "TriggerExecute(move," not in script and "Wait(0.5," not in script
unsafe=pair.replace("0,i);","0,DialogControlLastCreated());")
assert "RegisteredControl49\tControl\tgv_images" not in compile_pair(unsafe)[1]
print("PASS repeated image registration preserves rotation without replaying the animation chain")

# The asynchronous movement worker has no access to the previous control.
# The later synchronous helper creates its own item before it reads the cursor.
worker = """
trigger work = null;
void Move(){
    if(work==null){work=TriggerCreate("Motion");}
    TriggerExecute(work,false,false);
}
bool Motion(bool test,bool run){
    while(true){
        UnitSetPosition(null, UnitGetPosition(null), true);
        Wait(0.125,c_timeGame);
    }
    return true;
}
void Caption(int seconds){
    DialogCreate(200,100,c_anchorCenter,0,0,true);
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),20,20,c_anchorCenter,0,0,TextTimeFormat(StringToText(""),seconds),ColorWithAlpha(0,0,0,0),false,2.0);
}
"""
tail = """Move();
    TriggerExecute(next,true,true);
    while(false){CameraPan(1,UnitGetPosition(null),1.0,0.0,1.0,false);}
    Caption(20);
"""
program = worker+src.replace("int[4] gv_images", "int gv_images").replace("gv_images[3]", "gv_images")
program = program[:program.index("    DialogControlFadeTransparency")]+tail+program[program.index("    return true;",program.index("bool Start")):]
proof = facts(program)
assert "gv_images" in isolated_effects(proof,[])
for symbol in ("Move", "Motion", "work", "Caption", "next", "Tick"):
    assert "gv_images" not in isolated_effects(proof,[symbol]), symbol
script, report = compile_pair(program)
assert "RegisteredControl49\tControl\tgv_images" in report, report
stream = list(tokens(script))
verify(stream,pairs(stream),report.splitlines())
assert "UnitSetPosition(" not in script and "Caption(20)" not in script
for before, after in (
    ("Wait(0.125", "Wait(DialogControlLastCreated()"),
    ("Wait(0.125", "Wait(Unknown()"),
    ("while(false)", "if(testConds){return true;} while(false)"),
    ("Caption(20)", "Caption(DialogControlLastCreated())"),
    ("Caption(20);", ""),
    ("Caption(int seconds){", "Caption(int seconds){if(seconds<0){return;}"),
    ("CameraPan(1,", "CameraPan(DialogControlLastCreated(),"),
    ("work==null", "work!=null"),
    ("work = null", "work = other"),
    ("Move();", "Escape(work); Move();"),
):
    assert before in program
    assert "gv_images" not in isolated_effects(facts(program.replace(before,after)),[]), before
print("PASS asynchronous worker isolation, nested cursor reads and synchronous creator dominance")

# User helpers can run inside zero-trip loops before the next synchronous
# allocation. Inspect the helper call graph, never replay a gameplay effect.
nested = """
void Mark(unit subject){
    TextTagShow(TextTagLastCreated(),PlayerGroupSingle(UnitGetOwner(subject)),true);
}
void NameUnit(unit subject){
    Mark(subject);
}
""" + program.replace("Caption(20);", """
    while(false){
        UnitCreate(1,"Marine",0,1,Point(1,2),0.0);
        NameUnit(UnitLastCreated());
    }
    Caption(20);""")
proof=facts(nested)
assert "gv_images" in isolated_effects(proof,[])
for foreign in ("Mark","NameUnit"):
    assert "gv_images" not in isolated_effects(proof,[foreign])
script,report=compile_pair(nested)
assert "RegisteredControl49\tControl\tgv_images" in report
stream=list(tokens(script))
verify(stream,pairs(stream),report.splitlines())
assert "UnitCreate(" not in script and "NameUnit(" not in script
for old,new in (
    ("Mark(subject);","Mark(subject); Unknown();"),
    ("Mark(subject);","NameUnit(subject);"),
    ("TextTagLastCreated()", "DialogControlLastCreated()"),
    ("UnitLastCreated()", "GetUnit(DialogControlLastCreated())"),
    ("UnitGetOwner(subject)", "UnitGetOwner(subject,1)"),
    ("Caption(20);", ""),
    ("void Mark(unit", "int UnitGetOwner(unit u){return 1;} void Mark(unit"),
):
    assert old in nested
    assert "gv_images" not in isolated_effects(facts(nested.replace(old,new)),[]),old
print("PASS nested gameplay helpers, shadowed natives, recursion and foreign dependencies")

# Parameter forwarding does not evaluate arbitrary Galaxy expressions.
def forwarding(name, body):
    return """
trigger @namePending=null;
string @nameSlot;
void @name(string arg){
    @nameSlot=arg;
    if(@namePending==null){@namePending=TriggerCreate("@nameTask");}
    TriggerExecute(@namePending,false,false);
}
bool @nameTask(bool test,bool run){
    string input=@nameSlot;
    @body
    return true;
}
""".replace("@name", name).replace("@body", body)


pipeline = forwarding("Store", "int i=1;") + forwarding(
    "Relay", 'Store(CatalogFieldValueGet(c_gameCatalogButton,input,"Name",c_playerAny));')
pipeline += src.replace("int[4] gv_images", "int gv_images").replace("gv_images[3]", "gv_images").replace(
    "DialogControlFadeTransparency(gv_images[1],PlayerGroupAll(),0.1,50.0);", 'Relay("x");').replace(
    "TriggerEnable(next,true);", 'Relay("y");')
proof=facts(pipeline)
assert "gv_images" in isolated_effects(proof,[])
for name in ("Store","StoreTask","StorePending","Relay","RelayTask","RelayPending","Tick","next"):
    assert "gv_images" not in isolated_effects(proof,[name]), name
for old,new in (
    ("int i=1;", "int i=DialogControlLastCreated();"),
    ("int i=1;", "Relay(input);"),
    ("int i=1;", "Mystery();"),
    ("StoreSlot=arg;", "StoreSlot=Other(arg);"),
    ("StorePending==null", "StorePending!=null"),
    ("Store(Catalog", "Store(DialogControlLastCreated());Store(Catalog"),
    ('Relay("x")', "Relay(DialogControlLastCreated())"),
    ("TriggerExecute(next,true,false);","TriggerExecute(next,true,false);Use(DialogControlLastCreated());"),
):
    assert old in pipeline
    assert "gv_images" not in isolated_effects(facts(pipeline.replace(old,new)),[]), old
print("PASS nested worker parameter transfer and terminal dispatch")

# A literal cell has no loop selector to invalidate at suspension.
first = src.split("    TriggerEnable(next,true);")[0]
last = src[src.index("    return true;"):]
create = next(s for s in src.splitlines() if "CreateDialogItemLabel" in s)
burst = first + """
    TriggerExecute(next,true,false);
    SoundPlay(SoundLink("clip",-1),PlayerGroupAll(),100.0,0.0);
    Wait(0.1,c_timeGame);
""" + create + "\n" + last
assert "gv_images[]" in isolated_effects(facts(burst),[])
assert "gv_images[]" not in isolated_effects(facts(burst),["Tick"])
for bad in (burst.replace("gv_images[3]", "gv_images[testConds]"),
            burst.replace("100.0,0.0", "100.0,DialogControlLastCreated()"),
            burst.replace("0.1,c_timeGame", "Mystery(),c_timeGame")):
    assert not facts(bad)["dispatchControls"]

spin = first.split("    DialogControlFadeTransparency")[0].replace(
    "int[4] gv_images", "int gv_images; bool gv_play;").replace("gv_images[3]", "gv_images").replace(
    "    DialogCreate", "    int angle; DialogCreate") + """
    while(gv_play==true) {
        libNtve_gf_SetDialogItemRotation(gv_images,angle,PlayerGroupAll());
        angle+=2;
        Wait(0.0063,c_timeGame);
    }
""" + last
assert "gv_images" in isolated_effects(facts(spin),[])
for bad in (spin.replace("angle,Player", "DialogControlLastCreated(),Player"),
            spin.replace("angle+=2", "angle+=Mystery()"),
            spin.replace("0.0063", "DialogControlLastCreated()"),
            spin.replace("    return true;", "    Escape(DialogControlLastCreated()); return true;",1),
            spin.replace("gv_play==true", "Unknown()"),
            spin.replace("gv_images,angle", "gv_panel,angle")):
    assert "gv_images" not in isolated_effects(facts(bad),[])
print("PASS named motion after suspension and literal-cell dispatch through audio")
