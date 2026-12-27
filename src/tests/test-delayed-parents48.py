"""Only named, generation-checked parents can bridge a wait in editable scripts."""
import sys
from pathlib import Path
from xml.etree import ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate
from ums_scenario.templates import galaxy
from ums_scenario.parser.lexer import tokens, pairs
from widget_vm48 import widget_vm, install


def bind(source):
    files = {Path("scene.galaxy"):source}
    state = scan_scripts(ET.fromstring("<TriggerData><Root/></TriggerData>"), "", files)
    return state, next(iter(files.values()))


source = """
// 🌐 UI
int gv_dialog;
int gv_front;
int gv_back;
int gv_icon;
void Show() {
    DialogCreate(450,300,c_anchorCenter,0,0,false);
    gv_dialog = DialogLastCreated();
    DialogSetImageVisible(gv_dialog,false);
    DialogSetVisible(gv_dialog,PlayerGroupAll(),true);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),10,10,c_anchorCenter,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(1,1,1),c_triggerBlendModeNormal);
    gv_front = DialogControlLastCreated();
    Wait(0.5,c_timeGame);
    libNtve_gf_CreateDialogItemImage(gv_dialog,15,10,c_anchorCenter,0,0,StringToText(""),"button.dds",c_triggerImageTypeNormal,false,Color(1,1,1),c_triggerBlendModeNormal);
    gv_back = DialogControlLastCreated();
    Wait(0.1,c_timeGame);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),20,10,c_anchorCenter,0,0,StringToText(""),"icon.dds",c_triggerImageTypeNormal,false,Color(1,1,1),c_triggerBlendModeNormal);
    gv_icon = DialogControlLastCreated();
}
void Drop(){ DialogDestroy(gv_dialog); }
"""
state, generated = bind(source)
assert len([x for x in state.warnings if x.startswith("DelayedParent48\t")])==1
assert "CreateDialogItemImage(gv_dialog,20," in generated
assert "CreateDialogItemImage(DialogLastCreated(),10," in generated
assert "UMSL47_Claim(" in generated
assert not index(generated)["errors"]

# Simulate checkpoints before either child, between them and after both.
# Rebuilding the parent must not advance the handler across a later wait.
code, report = generate("", [], [], expanded=True, scripts=state)
assert report.count("ScalarWidgetFactory") == 4
assert "Wait(" not in state.scalar_widgets["gv_dialog"][1]
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_scalar_widgets import scalar_widgets, verify_scalar_widgets, verify_widget_preflight, verify_source_claims

def verify_recipes(program, inventory, original=generated):
    stream = list(tokens(program))
    ends = pairs(stream)
    rows = inventory.splitlines()
    fields = scalar_widgets(rows)
    verify_source_claims([original, program], fields, rows)
    verify_scalar_widgets(stream, ends, fields, rows)
    verify_widget_preflight(stream, ends, rows, set(fields))

verify_recipes(code, report)
try:
    verify_recipes(code.replace('"button.dds"', '"future.dds"'), report)
except ValueError as exc:
    assert "differs from source" in str(exc)
else:
    raise AssertionError("altered delayed artwork accepted")
late = "DelayedFactory48\tControl\tgv_back\tgv_dialog"
assert late in report
for changed in (report.replace(late, ""),
                report.replace(late, late.replace("gv_dialog","gv_unknown")),
                report.replace(late, late+"\n"+late),
                report+"\n"+late.replace("gv_back","gv_front"),
                report.replace("WidgetPreflight\tControl\tgv_back", "Removed")):
    try:
        verify_recipes(code, changed)
    except ValueError:
        continue
    raise AssertionError("invalid delayed factory metadata accepted")

vm = widget_vm(code)
install(vm,galaxy("WidgetIdentity"))
install(vm,galaxy("WidgetSlot"))
install(vm,galaxy("ObservedWidget"))
vm.eval("""
let gv_dialog=0,gv_front=0,gv_back=0,gv_icon=0,phase=0,saveAt=0;
const c_playerTypeUser=1, PlayerType=p=>Number(p<=3), c_maxPlayers=16, PlayerGroupAll=()=>1, DialogSetImageVisible=()=>{}, DialogSetVisible=()=>{}, c_timeGame=1;
function Wait(){if(++phase===saveAt)UMS_AutoSave()}
""")
install(vm,generated[generated.index("void Show()"):])
install(vm,code[code.index("void UMSX_Scalar"):code.index("void UMS_AutoRefresh")])
install(vm,code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
prepare = code[code.index("void UMS_AutoPrepareFields"):]
stream = list(tokens(prepare))
install(vm,prepare[:stream[pairs(stream)[4]].end])
vm.eval("""
for (let cycle=0;cycle<100;cycle++) {
    saveAt=cycle%3+1;
    bank.clear();phase=0;Show();
    if(saveAt===3)UMS_AutoSave();
    if(cycle%2===0)Drop();
    UMS_AutoPrepareFields();UMS_AutoPrepareFields();
    if(engine.size!==1 || pictures.size!==saveAt || errors.length)throw Error("phase "+saveAt+" "+pictures.size+" "+JSON.stringify(errors));
    for (const id of [gv_front,gv_back,gv_icon].slice(0,saveAt))
        if(pictures.get(id)!==gv_dialog)throw Error("wrong owner");
    Drop();
}
""")
print("PASS delayed controls x100 before, between and after waits, with live and destroyed parents")

array = source.replace("int gv_icon;", "").replace("int gv_back;", "int[3] gv_options;")
array = array.replace("gv_back", "gv_options[1]").replace("gv_icon", "gv_options[2]")
indexed, edited = bind(array)
assert set(indexed.scalar_widgets["gv_options[]"][1]) == {"gv_options[1]", "gv_options[2]"}
indexed_code, indexed_report = generate("", [], [], expanded=True, scripts=indexed)
assert indexed_report.count("ScalarWidgetFactory") == 4
verify_recipes(indexed_code, indexed_report, edited)
for broken in (
    array.replace("gv_options[2]", "gv_options[1]"),
    array.replace("gv_options[2]", "gv_options[3]"),
    array.replace("gv_options[2]", "gv_options[i]"),
    array.replace("20,10", "RandomInt(1,2),10"),
    array + "void Reg(){ TriggerAddEventDialogControl(t,0,gv_options[1],1); }",
):
    assert "gv_options[]" not in bind(broken)[0].scalar_widgets
print("PASS delayed array requires independent recipes for every registered slot")

# Scope decides ownership even if a global happens to start with "local_".
# Verify declarations, the actual projection and the whole packed recipe.
for prefix in ("libMyUI_gv_", "local_"):
    candidate = source.replace("gv_", prefix)
    result, output = bind(candidate)
    assert any(w.startswith("DelayedParent48\t") for w in result.warnings)
    assert f"CreateDialogItemImage({prefix}dialog,20," in output
    projected, summary = generate("", [], [], expanded=True, scripts=result)
    assert summary.count("ScalarWidgetFactory") == 4
    verify_recipes(projected, summary, output)
    # The same assignment to a function-local ID cannot cross a wait by
    # looking up a global with that name. Reject actual locals and shadows.
    local = candidate.replace(f"int {prefix}dialog;", "").replace(
        "void Show() {", f"void Show() {{ int {prefix}dialog;")
    local = local[:local.index("void Drop()")]
    for invalid in (local, candidate+f"void Conflict(int {prefix}dialog){{}}"):
        result, output = bind(invalid)
        assert not any(w.startswith("DelayedParent48\t") for w in result.warnings)
        assert "CreateDialogItemImage(DialogLastCreated(),20," in output

# Reject an ambiguous path before and after the sibling. An unrelated creator
# in a nested function also invalidates the previously selected parent.
for before in ("Other();", "DialogCreate(1,1,c_anchorCenter,0,0,false);",
               "gv_dialog=other;", "if (b) { Other(); }"):
    changed = source.replace("Wait(0.1", before+"\n    Wait(0.1")
    assert not index(changed)["widgets"]["delayedParents"]
    assert "CreateDialogItemImage(DialogLastCreated(),20," in bind(changed)[1]
for changed in (
    source.replace("gv_dialog,15,", "other,15,"),
    source.replace("gv_dialog,15,", "DialogLastCreated(),15,"),
    source.replace("Wait(0.5,c_timeGame);", ""),
    source.replace("Wait(0.1", "Other(); Wait(0.1")+
        "void Other(){ Nested(); } void Nested(){ DialogCreate(1,1,c_anchorCenter,0,0,false); }",
    source+"void Wait(fixed n,int clock){}",
):
    assert not index(changed)["widgets"]["delayedParents"]
assert "CreateDialogItemImage(DialogLastCreated(),20," in bind(source.replace("DialogDestroy(gv_dialog);","DialogDestroyAll();"))[1]
print("PASS delayed sibling binding, unicode offsets, hidden wait, shadowed owner and intervening effects")

private = """
trigger pending = null;
void Animate() {
    if (pending == null) {
        pending = TriggerCreate("AnimateCallback");
    }
    TriggerExecute(pending, false, false);
}
bool AnimateCallback(bool testConds, bool runActions) {
    DialogControlFadeTransparency(gv_front, PlayerGroupAll(), 1.0, 50.0);
    return true;
}
"""
via_callback = private + source.replace("Wait(0.5", "Animate(); Wait(0.5")
assert index(via_callback)["widgets"]["delayedParents"]
assert "CreateDialogItemImage(gv_dialog,20," in bind(via_callback)[1]
for unsafe in ("DialogCreate(1,1,c_anchorCenter,0,0,false);", "Wait(0.1,c_timeGame);",
               "DialogDestroy(gv_dialog);", "Unresolved();"):
    other = via_callback.replace("return true;", unsafe+" return true;")
    assert not index(other)["widgets"]["delayedParents"]
    assert "CreateDialogItemImage(DialogLastCreated(),20," in bind(other)[1]
assert not index(via_callback+"void More(){ TriggerExecute(pending,false,false); }")["widgets"]["delayedParents"]
print("PASS private dispatch only crosses a verified non-yielding presentation callback")

# Registration order determines stacking when two equally sized controls
# share a hit area. Declaration order is intentionally reversed.
buttons = source.replace("int gv_back;\nint gv_icon;", "int gv_icon;\nint gv_back;")
for width, art in [(15, "button"), (20, "icon")]:
    owner = "gv_dialog" if width == 15 else "DialogLastCreated()"
    buttons = buttons.replace(
        f'libNtve_gf_CreateDialogItemImage({owner},{width},10,c_anchorCenter,0,0,StringToText(""),"{art}.dds",c_triggerImageTypeNormal,false,Color(1,1,1),c_triggerBlendModeNormal);',
        f'libNtve_gf_CreateDialogItemButton({owner},20,10,c_anchorCenter,0,0,StringToText(""),StringToText(""),"{art}.dds");')
buttons += """
bool Pick(){
    if(EventDialogControl()==gv_icon){ GrantReward(); return true; }
    return false;
}
"""
button_state, button_source = bind(buttons)
assert button_state.delayed_siblings == [("gv_back", "gv_icon")]
button_code, button_report = generate("", [], [], expanded=True, scripts=button_state)
assert button_report.count("DelayedFactory48") == 2, button_report[:600]
verify_recipes(button_code, button_report, button_source)
order = "SiblingOrder49\tgv_back\tgv_icon"
assert order in button_report
try:
    verify_recipes(button_code, button_report.replace(order, "SiblingOrder49\tgv_icon\tgv_back"), button_source)
except ValueError as exc:
    assert "sibling order" in str(exc)
else:
    raise AssertionError("incorrect sibling order accepted")
damaged = button_code.replace("if (umsSiblingRepair49_0 &&", "if (true &&", 1)
try:
    verify_recipes(damaged, button_report, button_source)
except ValueError as exc:
    assert "guarded sibling repair" in str(exc)
else:
    raise AssertionError("unconditional sibling retirement accepted")
button_vm = widget_vm(button_code)
for module in ("WidgetIdentity", "WidgetSlot", "ObservedWidget"):
    install(button_vm, galaxy(module))
button_vm.eval("""
let gv_dialog=0,gv_front=0,gv_back=0,gv_icon=0;
const PlayerGroupAll=()=>1, DialogSetImageVisible=()=>{}, DialogSetVisible=()=>{};
const Wait=()=>{}, c_timeGame=1, buttons=new Set(), c_maxPlayers=4;
const PlayerType=()=>1,c_playerTypeUser=1;
let failCreation=false;
function libNtve_gf_CreateDialogItemButton(parent){
    if(failCreation)return 0;
    let id=libNtve_gf_CreateDialogItemImage(parent);
    buttons.add(id);
    return id;
}
function EventDialogControl(){return topButton();}
function topButton(){
    // In this fixture all buttons overlap and have equal priority.
    return [...pictures.keys()].filter(id=>buttons.has(id)).pop();
}
""")
install(button_vm, button_source[button_source.index("void Show()"):])
install(button_vm, button_code[button_code.index("void UMSX_Scalar"):button_code.index("void UMS_AutoRefresh")])
install(button_vm, button_code[button_code.index("void UMS_AutoSave"):button_code.index("void UMS_AutoRestore")])
prepare = button_code[button_code.index("void UMS_AutoPrepareFields"):]
stream = list(tokens(prepare))
install(button_vm, prepare[:stream[pairs(stream)[4]].end])
button_vm.eval("""
Show();
if(topButton()!==gv_icon)throw Error("unexpected original stacking");
UMS_AutoSave();
for(let cycle=1;cycle<=100;cycle++){
    let old=gv_icon;
    if(cycle%2===0)Drop();
    else UMSL47_DialogControlDestroy(gv_back);
    UMS_AutoPrepareFields();
    let repaired=gv_icon;
    UMS_AutoPrepareFields();
    if(repaired!==gv_icon)throw Error("unnecessary second repair");
    if(topButton()!==gv_icon || old===gv_icon || pictures.size!==3 || errors.length)
        throw Error("reversed button stacking");
    if(!Pick() || grants!==cycle)throw Error("wrong click destination");
}
// Losing only the upper button must not invalidate the lower handle.
let bottom=gv_back;
UMSL47_DialogControlDestroy(gv_icon); UMS_AutoPrepareFields();
if(gv_back!==bottom || topButton()!==gv_icon)throw Error("unaffected lower sibling changed");
// A failed first constructor must leave surviving siblings alone.
let upper=gv_icon;
failCreation=true;
UMSL47_DialogControlDestroy(gv_back); UMS_AutoPrepareFields();
if(!errors.length || upper!==gv_icon || !pictures.has(upper))throw Error("failed repair destroyed sibling");

""")
print("PASS delayed overlapping buttons keep construction order despite reversed declarations")

# A random choice may separate window setup and the final child.
# Reconstruction must preserve its result without evaluating RandomInt again.
choice = """
int gv_panel;
int gv_caption;
int gv_result;
void Present(){
    DialogCreate(150,75,c_anchorTop,0,50,true);
    gv_panel=DialogLastCreated();
    DialogSetImageVisible(gv_panel,false);
    gv_result=RandomInt(1,6);
    libNtve_gf_CreateDialogItemLabel(gv_panel,150,50,c_anchorTop,20,40,StringToText(""),ColorWithAlpha(0,0,0,0),false,2.0);
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,40.0);
    gv_caption=DialogControlLastCreated();
}
void Drop(){DialogDestroy(gv_panel);}
"""
state, original = bind(choice)
program, inventory = generate("", [], [], expanded=True, scripts=state)
assert "DelayedFactory48\tControl\tgv_caption\tgv_panel" in inventory
assert "RandomInt" not in program
verify_recipes(program, inventory, original)
for mutation in ("0.0,41.0", "1.0,40.0"):
    damaged = program.replace("0.0,40.0", mutation)
    assert damaged != program
    try:
        verify_recipes(damaged, inventory, original)
    except ValueError as exc:
        assert "differs from source" in str(exc)
    else:
        raise AssertionError("altered fade survived verification")
for mutation in ("1.0,40.0", "0.0,Compute()", "0.0,gv_result"):
    assert "gv_caption" not in bind(choice.replace("0.0,40.0",mutation))[0].scalar_widgets
print("PASS independent caption restores the instant fade without rerolling a random choice")

vm = widget_vm(program)
for module in ("WidgetIdentity", "WidgetSlot", "ObservedWidget"):
    install(vm, galaxy(module))
vm.eval("""
let gv_panel=0,gv_caption=0,gv_result=0,rolls=0,fades=[];
const c_anchorTop=1, PlayerGroupAll=()=>1, DialogSetImageVisible=()=>{};
const libNtve_gf_CreateDialogItemLabel=libNtve_gf_CreateDialogItemImage;
const ColorWithAlpha=Color;
function RandomInt(){return ++rolls;}
function UMSX_Fade(id,group,duration,value){
    if(!pictures.has(id)||duration!==0||value!==40)throw Error("bad fade");
    fades.push(id);
}
const DialogControlFadeTransparency=UMSX_Fade;
""")
install(vm, original[original.index("void Present"):])
install(vm, program[program.index("void UMSX_Scalar"):program.index("void UMS_AutoRefresh")])
install(vm, program[program.index("void UMS_AutoSave"):program.index("void UMS_AutoRestore")])
prepare = program[program.index("void UMS_AutoPrepareFields"):]
stream = list(tokens(prepare))
install(vm, prepare[:stream[pairs(stream)[4]].end])
vm.eval("""
for(let i=1;i<=100;i++){
    bank.clear(); fades=[]; Present(); UMS_AutoSave();
    const previous=gv_caption;
    Drop(); UMS_AutoPrepareFields(); UMS_AutoPrepareFields();
    if(rolls!==i || previous===gv_caption || pictures.get(gv_caption)!==gv_panel ||
       fades.length!==2 || fades[1]!==gv_caption || pictures.size!==1 || errors.length)
        throw Error("caption rebuild "+JSON.stringify(errors));
    Drop();
}
""")
print("PASS 100 recreated captions with one fade per new handle and no extra random draw")
