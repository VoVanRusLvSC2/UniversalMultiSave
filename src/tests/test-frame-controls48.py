"""An integer used as a control across a suspension must follow its binding."""
from pathlib import Path
import xml.etree.ElementTree as ET
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.compiler.live_owners import raw_kinds
from ums_scenario.waits import expand_waits
from ums_scenario.verification.widget_factory import verify_frame_controls
from ums_scenario.parser.lexer import tokens, pairs
import quickjs

from ums_scenario.compiler.frames import frame_io
from ums_scenario.compiler.worker import wait_worker
from ums_scenario.templates import galaxy
from widget_vm48 import install
from ums_scenario.analysis.frame_controls import FrameControls

original = """
int gv_box;
int gv_check;
int gv_other;
void Init() {
    DialogCreate(1,2,3,4,5,false);
    gv_box=DialogLastCreated();
    DialogControlCreate(gv_box,c_triggerControlTypeCheckBox);
    gv_check=DialogControlLastCreated();
    DialogControlCreate(gv_box,c_triggerControlTypeButton);
    gv_other=DialogControlLastCreated();
}
"""
body = """
    int uwFrame1v0;
    // Actions
    if (!runActions) {return true;}
    uwFrame1v0 = gv_check;
    Wait(1.0, c_timeGame);
    libNtve_gf_SetDialogItemChecked(uwFrame1v0, true, PlayerGroupAll());
    return true;
"""


def check(text, accepted, sources=(original,)):
    bindings = FrameControls.from_sources(sources)
    worker, count, widths = wait_worker("gt_Menu", text, 1, frame_controls=bindings)
    assert count == 1
    assert (widths.get("control", 0) == 1) == accepted, widths
    column = "uwDatacontrol1" if accepted else "uwDataint1"
    assert f"uwFrame1v0={column}[uwSlot]" in worker
    assert f"{column}[uwSlot]=uwFrame1v0" in worker


check(body, True)
check(body.replace("int uwFrame1v0;", "int uwFrame1v0;\n    int gv_check;"), False)
copy = "uwFrame1v0 = gv_check;"
nested = body.replace(copy, "if (ready) {\n    " + copy).replace("    return true;", "    }\n    return true;")
check(nested, True)
check(body.replace(copy, "if (ready) { " + copy + " }"), False)
check(body.replace(copy, "if (ready) { " + copy + " } else {").replace(
    "    return true;", "    }\n    return true;"), False)
check(body.replace("gv_check;", "gv_other;"), True)
check(body.replace("gv_check;", "5;"), False)
check(body.replace("Wait(", "uwFrame1v0 += 1;\n    Wait("), False)
check(body.replace("Wait(", "Log(uwFrame1v0);\n    Wait("), False)
check(body.replace("gv_check;", "gv_box;"), False)
check(body.replace("gv_check;", "gv_check;\n    uwFrame1v0=gv_other;"), False)
check(body, False, (original, "void libNtve_gf_SetDialogItemChecked(int a,bool b,playergroup g){}"))
check(body.replace("uwFrame1v0, true", "gv_check, uwFrame1v0==1"), False)
print("PASS suspended control parameter follows the registered widget, rejects numeric and mixed uses")

# Run the emitted transfer with a new session reusing the old numeric ID.

worker, _, widths = wait_worker("gt_Menu", body, 1, frame_controls=FrameControls.from_sources([original]))
runtime = frame_io({1: ("gt_Menu", worker, 1, widths)}, 0)
assert 'UMSW48_ValidControlKey(k+"control1")' in runtime
vm = quickjs.Context()
install(vm, galaxy("WaitControl48"))
ctrl = galaxy("ControlIndex")
install(vm, ctrl[ctrl.index("void UMSW_ResetButtons"):].replace("string UMSW_Key", "void UMSW_Key"))
start = runtime.index("void UMSW_Fields(")
install(vm, runtime[start:runtime.index("\n}", start)+2])
vm.eval("""
let uwButtonIds=[],uwButtonKeys=[],uwButtonCount=0,uwOwner=[0,1],uwDatacontrol1=[0,0];
const bank=new Map();
function UMS_SaveString(k,v){bank.set(k,v)}
let problem="";
function DataTableSetString(_,k,v){problem=k+" "+v}
function UMS_LoadString(k){return bank.get(k)??""}
for(let i=1;i<=100;i++){
    const old=i+1,fresh=i+201;
    UMSW_ResetButtons();
    UMSW_Track("checkbox",old);
    uwDatacontrol1[1]=old;
    UMSW_Fields(1,"slot",true);
    if(bank.get("slotcontrol1")!=="checkbox")throw Error("raw ID in bank");
    UMSW_ResetButtons();
    UMSW_Track("foreign",old);
    UMSW_Track("checkbox",fresh);
    UMSW_Fields(1,"slot",false);
    if(uwDatacontrol1[1]!==fresh||uwOwner[1]!==1)throw Error("wrong target");
}
if(!UMSW48_ValidControlKey("slotcontrol1"))throw Error("existing key");
UMSW_ResetButtons();
UMSW_Fields(1,"slot",false);
if(uwOwner[1]!==0||!problem.startsWith("UMS.VerifyError"))throw Error("lost binding");
bank.delete("slotcontrol1");
if(UMSW48_ValidControlKey("slotcontrol1")||!problem.startsWith("UMS.Block"))throw Error("absent key");
bank.set("slotcontrol1","-");
if(!UMSW48_ValidControlKey("slotcontrol1"))throw Error("null handle");
""")
print("PASS emitted wait field remaps the checkbox despite ID reuse across 100 loads")

# Two calls park independently. The second wait must not serialize the
# already consumed control, even if its old ID has been recycled.
two = body.replace("    int uwFrame1v0;", "    int uwFrame1v0;\n    int second;")
two = two.replace("Wait(1.0, c_timeGame);", "BankSave(gv_options[1]);\n    BankWait(gv_options[1]);")
two = two.replace("    return true;", """
    second = gv_other;
    BankSave(gv_options[1]);
    BankWait(gv_options[1]);
    libNtve_gf_SetDialogItemChecked(second, true, PlayerGroupAll());
    return true;""")
paired, count, _ = wait_worker("gt_Menu", two, 1, frame_controls=FrameControls.from_sources([original]))
assert count == 2
for variable in ("uwFrame1v0", "second"):
    cell = paired.split(variable+"=uwDatacontrol",1)[1].split("[",1)[0]
    target = "uwDatacontrol"+cell+"[uwSlot]="
    assert paired.count(target+variable+";") == 1
    assert paired.count(target+"0;") == 1
print("PASS bank barriers retain only live checkbox arguments on each suspension")

# Verify the serialized worker, including custom source-only callbacks.
source = original + """
trigger gt_Menu;
bool gt_Menu_Func(bool testConds, bool runActions) {
""" + body + """
}
void Start(){gt_Menu=TriggerCreate("gt_Menu_Func");}
"""
root = ET.fromstring("<TriggerData><Root/></TriggerData>")
_, runtime, report = expand_waits(root, "", local_files={Path("hud.galaxy"): source},
                                  frame_controls=FrameControls.from_sources([source]))
assert report.count("WaitControl48") == 1, report


def verify(script):
    stream = list(tokens(script))
    assert verify_frame_controls(stream, pairs(stream), report.splitlines()) == 1


verify(runtime)
for old, new in (("uwFrame1v0=uwDatacontrol", "uwFrame1v0=uwDataint"),
                 ("UMSW_Key(uwDatacontrol1[i]));", "IntToString(uwDatacontrol1[i]));")):
    assert old in runtime
    try:
        verify(runtime.replace(old, new))
    except ValueError as exc:
        assert "wait control" in str(exc)
    else:
        raise AssertionError("damaged control transfer accepted")
print("PASS custom wait report requires typed restoration and stable key encoding in emitted script")

# Constructor access is conditional on a complete caller inventory.

borrowed = original + """
void Apply(int target) {
    Wait(0.5,c_timeGame);
    libNtve_gf_SetDialogItemChecked(target,true,PlayerGroupAll());
}
void First(){ Apply(gv_check); }
void Second(){ Apply(gv_check); }
"""
owners = {"gv_check":"gv_box"}


def candidates(script, *callers):
    return dict(raw_kinds(index(script), owners, {}, wait_sites={"gv_check":callers}))


assert not candidates(borrowed)
assert not candidates(borrowed, "First")
assert not candidates(borrowed, "First", "First")
assert candidates(borrowed, "Second", "First") == {"gv_check":"c_triggerControlTypeCheckBox"}
for escape in ("Store(target);", "target += 1;", "int alias=target;", "gv_other=target;"):
    assert not candidates(borrowed.replace("Wait(", escape+" Wait("), "First", "Second")
print("PASS suspended control construction requires matching callers, no escapes or missing typed frames")

query = """
void Read(int target, int p) {
    if ((libNtve_gf_DialogItemIsChecked(target,p) == false)) { Record(); }
    BankSave(gv_options[p]);
}
void Third(){ Read(gv_check,EventPlayer()); }
"""
assert candidates(borrowed + query, "First", "Second")
event_query = query.replace("EventPlayer()", "EventUnitPropertyChangeInt()")
assert candidates(borrowed + event_query, "First", "Second")
for changed in (event_query.replace("ChangeInt()", "ChangeInt(1)"),
                event_query + "int EventUnitPropertyChangeInt(){return 1;}",
                query.replace("if (", "Wait(1.0,0); if ("),
                query.replace("Record();", "Remember(target);"),
                query.replace("target,p)", "target,DelayedSeat())"),
                query.replace("EventPlayer()", "WaitForPlayer()"),
                query + "bool libNtve_gf_DialogItemIsChecked(int a,int b){return false;}"):
    assert not candidates(borrowed + changed, "First", "Second")
print("PASS a verified entry read can coexist with sleeping writers without leaking the parameter")

# A loop can run after the last control assignment. Its reachable calls
# must never read LastCreated, even inside another helper or argument.
loop = borrowed.replace("void Init() {", "void Init() { int i;").replace(
    "DialogControlCreate(gv_box,c_triggerControlTypeButton);\n    gv_other=DialogControlLastCreated();",
    """i=1;
    for (;i<4;i+=1) {
        if (PlayerStatus(i)==1) { Apply(gv_check); }
    }
    return;""").replace("Wait(0.5,c_timeGame);", "BankWait(gv_options[1]);")
assert not candidates(loop, "First", "Second")
assert candidates(loop, "First", "Second", "Init")
for late in ("Remember();", "DialogControlLastCreated();", "int k=DialogControlLastCreated();",
             "BankSave(gv_options[DialogControlLastCreated()]);", "Apply(target);"):
    assert not candidates(loop.replace("BankWait(", late + " BankWait("), "First", "Second", "Init")
for tail in ("DialogControlLastCreated();", "External();"):
    assert not candidates(loop.replace("return;", tail + " return;"), "First", "Second", "Init")
assert not candidates(loop.replace("BankWait(gv_options[1])", "BankWait()"), "First", "Second", "Init")
print("PASS terminal loop requires independent transitive calls and complete typed worker coverage")
