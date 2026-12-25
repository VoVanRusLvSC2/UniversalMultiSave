"""Direct constructor results retain identity without replaying argument expressions."""
import xml.etree.ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.presentation import binding_key
from ums_scenario.frontend.recovery_ast import index, verify_worker

source = """
// 🚀 non-BMP before all constructor spans
int gv_window;
int gv_panel;
int gv_item;
int gv_child;
int gv_mixed;
void Build() {
    gv_window = DialogCreate(1,2,3,Offset(),5,false);
    gv_panel = DialogControlCreate(gv_window,1);
    gv_item = DialogControlCreateFromTemplate(gv_window,2,"Label");
    gv_child = DialogControlCreateInPanel(gv_panel,3);
    gv_mixed = DialogControlCreateInPanelFromTemplate(gv_panel,4,"Button");
    gv_mixed = Foreign();
}
void Drop() { DialogDestroy(gv_window); }
"""
files = {"menu": source}
state = scan_scripts(ET.fromstring("<TriggerData/>"), "", files)
assert state.observed_widgets == {
    "gv_window": "Dialog", "gv_panel": "Control", "gv_item": "Control", "gv_child": "Control"
}, state.observed_widgets
assert not state.scalar_widgets and not state.widget_recipes
out = files["menu"]
verify_worker(out)
assert out.count("Offset()") == 1
from ums_scenario.frontend.recovery_ast import dialog_retirements
assert not dialog_retirements(out)["all_controls"]
assert "DialogControlDestroyAll" not in out
assert state.direct_claims == set(state.observed_widgets)
code, _ = generate("", [], [], expanded=True, scripts=state)
verify_worker(code)
for field, kind, start in index(source)["widgets"]["directWidgets"]:
    name = dict(index(source)["widgets"]["constructors"])[start]
    if field == "gv_mixed":
        assert f"{field} = UMSL47_{name}(" in out
        continue
    key = binding_key(field, kind)
    control = str(kind == "Control").lower()
    assert f'{field} = UMSL47_Claim("{key}",{control},UMSL47_{name}(' in out
    assert code.count(f"UMSL47_Owns(k,{control},{field})") == 2
    assert f"UMS_SaveInt(k,{field})" not in code
    if kind == "Control":
        assert f'UMSL47_Owns("{key}",true,id)' in code
for bad in (source.replace("Offset(),5", "Offset()"),
            "int DialogCreate(int a,int b,int c,int d,int e,bool f){return 1;}"+source):
    assert not any(name=="DialogCreate" for _,name in index(bad)["widgets"]["constructors"])
print("PASS direct UI results, nested panels, templates, mixed writers and SDK shadowing")

# Destroying only the contents of one window leaves its own binding alive.
bulk = source.replace("DialogDestroy(gv_window)", "DialogControlDestroyAll(SelectWindow())")
files = {"menu": bulk}
after_clear = scan_scripts(ET.fromstring("<TriggerData/>"), "", files)
assert after_clear.observed_widgets == state.observed_widgets, after_clear.observed_widgets
assert files["menu"].count("UMSL47_DialogControlDestroyAll(SelectWindow())") == 1
assert files["menu"].count("SelectWindow()") == 1
after_source = files["menu"]
verify_worker(after_source)
assert dialog_retirements(after_source)["all_controls"]
for unsafe in ("void DialogControlDestroyAll(int id) {}" + bulk,
               bulk.replace("SelectWindow()", "gv_window, gv_panel"),
               bulk.replace("DialogControlDestroyAll(SelectWindow())", "DialogDestroyAll()")):
    files = {"menu": unsafe}
    assert not scan_scripts(ET.fromstring("<TriggerData/>"), "", files).observed_widgets
    assert files["menu"] == unsafe
files = {"menu": bulk, "helper": "void DialogControlDestroyAll(int id) {}"}
assert not scan_scripts(ET.fromstring("<TriggerData/>"), "", files).observed_widgets
assert files["menu"] == bulk
print("PASS scoped control retirement, single argument evaluation and rejection of opaque destroy calls")

# Drive the emitted include, both field passes and the fade loop. The engine
# reuses a former panel child ID for an unrelated widget on the same dialog.
import quickjs
from widget_vm48 import install

vm = quickjs.Context()
vm.eval("""
let table=new Map(), bank=new Map(), logs=[], reads=[], held=[];
const IntToString=String;
function DataTableValueExists(_,k){return table.has(k)}
function DataTableGetInt(_,k){return table.get(k)}
function DataTableGetBool(_,k){return table.get(k)}
function DataTableSetInt(_,k,v){table.set(k,v)}
function DataTableSetBool(_,k,v){table.set(k,v)}
function DataTableSetString(_,k,v){logs.push(v)}
function UMS_SaveBool(k,v){bank.set(k,v)}
function UMS_SaveString(k,v){bank.set(k,v)}
function UMS_LoadBool(k){return bank.get(k)}
function UMSL47_LinkBegin(){}
function UMSL47_LinkEnd(){}
function UMSL_Widget(k,id,owner,control,save){
    if(save)UMS_SaveBool(k+"UILive",true);
    reads.push(id);
}
function UMSX_HoldControl(id){held.push(id)}
function Offset(){return 0}
function Foreign(){return 0}
function SelectWindow(){return gv_window}
function DialogCreate(){return 7}
function DialogControlGetDialog(){return 7}
function DialogControlCreate(){return 10}
function DialogControlCreateFromTemplate(){return 11}
function DialogControlCreateInPanel(){return 12}
function DialogControlCreateInPanelFromTemplate(){return 13}
function DialogControlDestroyAll(){}
""")
install(vm, after_source.replace("\nint gv_", "\nlet gv_"))
for name in ("UMSL47_Widget", "UMS_AutoSave", "UMS_AutoPrepareFields", "UMSF48_WidgetFades"):
    start = code.index("void " + name + "(")
    install(vm, code[start:code.index("\n}",start)+2])
vm.eval("""
table.set("UMS.fadeEnd.12",true);
for(let n=0;n<100;n++){
    Build(); reads=[]; logs=[]; held=[];
    UMS_AutoSave();
    if(reads.join()!=="7,10,11,12")throw Error("incomplete capture");
    Drop();
    UMSL47_RegisterControl(12);
    reads=[];
    UMS_AutoPrepareFields();
    UMSF48_WidgetFades(true);
    if(reads.join()!=="7"||held.length||logs.length!==3)throw Error("stale handle access");
    Build(); reads=[]; logs=[];
    UMS_AutoPrepareFields();
    UMSF48_WidgetFades(false);
    if(reads.join()!=="7,10,11,12"||held.join()!=="12"||logs.length)throw Error("lost new owner");
}
""")
print("PASS direct slot ownership across scoped clears, reused IDs, fade and reacquisition x100")

# A guarded window can survive while the control moves to another slot.
from ums_scenario.verification.widget_claims import verify_observed_claims
from ums_scenario.verification.widget_fades import verify_widget_fades
from ums_scenario.parser.lexer import tokens, pairs

guarded = """
int gv_panel; int[3] gv_tab;
void Open(int n) {
    DialogCreate(1,2,3,4,5,false);
    gv_panel = DialogLastCreated();
    DialogControlCreate(gv_panel, c_triggerControlTypeButton);
    gv_tab[n] = DialogControlLastCreated();
    DialogControlSetEnabled(gv_tab[n], PlayerGroupAll(), false);
    DialogDestroy(DialogLastCreated());
}
"""
files = {"menu":guarded}
state = scan_scripts(ET.fromstring("<TriggerData/>"), "", files)
code, report = generate("", [], [], expanded=True, scripts=state)
verify_worker(code)
assert "gv_tab[]" in state.direct_claims
assert code.count("UMSL48_OwnsChild(k,gv_tab[i0],gv_panel)") == 2
assert verify_observed_claims(files.values(),report.splitlines()) == 1
stream = list(tokens(code))
assert verify_widget_fades(stream,pairs(stream),report.splitlines()) == 1
vm.eval("""
Build();
UMSL47_Claim("slot",true,10);
if(!UMSL48_OwnsChild("slot",10,7))throw Error("valid slot rejected");
if(UMSL48_OwnsChild("slot",10,8))throw Error("foreign parent");
table.set("UMS.ui.retired.7",true);
if(UMSL48_OwnsChild("slot",10,7))throw Error("retired window");
table.delete("UMS.ui.retired.7");
UMSL47_DialogControlDestroyAll(7);
if(UMSL48_OwnsChild("slot",10,7))throw Error("retired generation");
""")
print("PASS retained window slots verify the assigned control, parent and child generation")

from ums_scenario.verification.widget_claims import verify_guarded_transfers
assert verify_guarded_transfers(stream, report.splitlines()) == 1
for broken in (code.replace("UMSL_Widget(k,0,0,true,true)", "UMSL_Widget(k,1,1,true,true)"),
               code.replace("UMSL48_OwnsChild(k,gv_tab[i0],gv_panel)", "true")):
    try:
        verify_guarded_transfers(list(tokens(broken)), report.splitlines())
    except ValueError as exc:
        assert "Invalid guarded transfer" in str(exc)
    else:
        raise AssertionError("Corrupt guarded slot accepted")

branch = """
int gv_hint;
void Hint(int mode) {
    if(mode==1) { libNtve_gf_CreateDialogItemLabel(1,10,20,1,0,0,StringToText("L"),Color(1,2,3),false,0.0); }
    else { if(mode==2) { libNtve_gf_CreateDialogItemButton(2,10,20,1,0,0,StringToText(""),StringToText("B"),""); } }
    gv_hint=DialogControlLastCreated();
    DialogDestroy(other);
}
"""
files={"menu":branch}
state=scan_scripts(ET.fromstring("<TriggerData/>"), "", files)
code, report=generate("",[],[],expanded=True,scripts=state)
verify_worker(code)
assert state.branch_claims == {"gv_hint":2}
assert code.count("UMSL47_Owns(k,true,gv_hint)")==2
assert verify_observed_claims(files.values(),report.splitlines()) == 1
assert "gv_hint=DialogControlLastCreated();" in files["menu"]
try:
    verify_observed_claims([files["menu"].replace("; UMSL47_Claim(", "; Other(); UMSL47_Claim(",1)],report.splitlines())
except ValueError as exc:
    assert "branch creator" in str(exc)
else:
    raise AssertionError("Moved branch stamp accepted")
print("PASS only taken constructor branches stamp conditional last-created controls")

# Run the emitted branch and animation dispatch with one unrelated
# LastCreated value between two legitimate assignments.
vm.eval("""
let other=91, lastHint=0, gv_hint=0;
function DialogDestroy(){}
function DialogControlLastCreated(){return lastHint;}
function StringToText(s){return s;}
function Color(){return 0;}
function libNtve_gf_CreateDialogItemLabel(){return lastHint=30;}
function libNtve_gf_CreateDialogItemButton(){return lastHint=31;}
""")
install(vm,files["menu"][files["menu"].index("void Hint("):])
start=code.index("void UMSF48_WidgetFades(")
install(vm,code[start:code.index("\n}",start)+2])
vm.eval("""
for(let i=30;i<=32;i++)table.set("UMS.fadeEnd."+i,true);
for(let n=0;n<100;n++){
    held=[];
    Hint(1); UMSF48_WidgetFades(true);
    lastHint=32; UMSL47_DialogControlLastCreated();
    Hint(0); UMSF48_WidgetFades(false);
    if(gv_hint!==32 || held.join()!=="30")throw Error("fallthrough changed the map or claimed another control");
    Hint(2); UMSF48_WidgetFades(false);
    if(held.join()!=="30,31")throw Error("missing second branch");
}
""")
print("PASS conditional capture x100 preserves the original getter but ignores unrelated animation targets")
