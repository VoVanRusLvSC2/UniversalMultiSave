"""A shared image array needs independent lifetime checks for each parent."""
import quickjs
from types import SimpleNamespace
from widget_vm48 import install
from ums_scenario.compiler.image_cells import bind, emit
from ums_scenario.compiler.pending_ui import StageCase
from ums_scenario.analysis.globals import StagedBindings
from ums_scenario.templates import galaxy
from ums_scenario.frontend.recovery_ast import index


path = "gv_images[i0]"
source = """
int[5] gv_images;
void A(){ int cell; cell=2; gv_images[cell]=DialogControlLastCreated(); }
void B(){ int cell; cell=3; gv_images[cell]=DialogControlLastCreated(); }
"""
staged = StagedBindings()
triggers = {}
for cell, func, parent in [(2, "A", "gv_left"), (3, "B", "gv_right")]:
    trigger = "gt_" + func
    triggers[trigger] = func
    edges = {1:(parent, False), 2:("gv_images[cell]", True)}
    staged[cell] = trigger, tuple(edges.values())
    case = StageCase(2, True, f"DialogControlCreate({parent}, c_triggerControlTypeImage)",
                     [], (("uwDataint1", "5", str(cell)),))
    staged.record(cell, edges, {"cell":"uwDataint1"}, [case])


def routes(code):
    report = [f"Partial\tControl\t{path}\tExisting control"]
    scripts = SimpleNamespace(staged_bindings=staged, include_names=set())
    return bind(code, scripts, triggers, {"gv_left", "gv_right"},
                [(path, "Control", [("i0", 5)])], report, set())


cells = routes(source)[path]
assert cells == ((2, "gv_left"), (3, "gv_right"))
for other in ("Alien(gv_images[2]);", "gv_images[2]=0;", "gv_images[1]=DialogControlLastCreated();"):
    assert not routes(source + "void Other(){"+other+"}")
assert not routes(source.replace("images[cell]", "images[next]"))

initialized = source + """
void InitGlobals(){gv_images[2]=c_invalidDialogControlId;}
void InitMap(){InitGlobals();}
"""
assert routes(initialized)[path] == cells
assert not routes(initialized + "void Reset(){InitGlobals();}")
assert not routes(initialized.replace("InitGlobals();", "if(true){InitGlobals();}"))

vm = quickjs.Context()
vm.eval("""
let controls=new Map(), bank=new Map(), retired=[], error="", serial=40;
const c_triggerControlTypeImage=7, c_invalidDialogControlId=-1;
function UMS_SaveInt(k,v){bank.set(k,v)}
function UMS_LoadInt(k){return bank.get(k)||0}
function UMS_LoadBool(k){return bank.get(k)===true}
function DataTableSetString(_,k,v){error=v}
function DataTableGetString(_,k){return error}
function UMSX_StockPosition47(){}
let seatValid=true;
function UMSX_CheckStock47(key){if(bank.get(key+"Child")!==2)throw Error("missing presence")}
function UMSF49_Built(){return seatValid}
function UMS_RegisterControl(){}
function UMSL47_ForgetControl(id){retired.push(id)}
function DialogControlDestroy(id){controls.delete(id)}
function DialogControlGetDialog(id){return controls.get(id)[0]}
function DialogControlGetType(id){return controls.get(id)[1]}
function DialogControlCreate(parent,type){controls.set(++serial,[parent,type]);return serial}
let gv_left=11, gv_right=12, gv_images=[0,0,DialogControlCreate(11,7),0,99];
""")
helper = galaxy("ImageCell50")
assert not index(helper)["errors"]
install(vm,helper)
output = SimpleNamespace(checks=[],stock_checks=[])
for save, operation in ((True, "capture"), (False, "restore")):
    body = emit(cells, path, path, save, "", output)
    vm.eval("function "+operation+"(){for(let i0=0;i0<5;i0++){let k='X'+i0;"+body+"}}")
assert len(output.checks)==len(output.stock_checks)==2
vm.eval("""
capture();
bank.set("leftLive",true);
for(let count=0;count<100;count++){
    DialogControlDestroy(gv_images[2]);
    gv_images[2]=-1;
    gv_images[3]=DialogControlCreate(12,7);
    restore();restore();
    if(error || controls.size!==1 || gv_images[3]!==0 || gv_images[4]!==99 ||
       !UMSF50_CellCheck("X2",gv_images[2],11) || !UMSF50_CellCheck("X3",gv_images[3],12))
       throw Error("failed rollback "+count);
}
""")
assert vm.eval("retired.length===100 && UMSF50_CellRecord('X2','left')")
assert vm.eval("seatValid=false; !UMSF50_CellRecord('X2','left') && !UMSF50_CellCheck('X2',gv_images[2],11)")
assert vm.eval("seatValid=true; !UMSF50_CellRecord('X2','missing')")
assert vm.eval("bank.set('X2Child',5); !UMSF50_CellRecord('X2','left')")
assert vm.eval("""
bank.set('X2Child',2);error="";
let foreign=DialogControlCreate(11,7);
gv_images[3]=foreign;
restore();
error.includes('Foreign') && controls.has(foreign) && retired.length===100
""")
print("PASS shared image cells, 100 repeated rollbacks, damaged record and foreign parent")

assert vm.eval("""
error="";
let reset=true;
for(let i=0;i<100;i++){
    let empty=i%2 ? 0 : -1;
    let other=i%2 ? -1 : 0;
    reset=reset && UMSF50_CellSave("vacant",empty,12) && UMSF50_CellRecord("vacant","right");
    let future=DialogControlCreate(12,7);
    let restored=UMSF50_CellRestore("vacant",future,12);
    reset=reset && restored===empty && !controls.has(future)
        && UMSF50_CellRestore("vacant",restored,12)===empty
        && UMSF50_CellCheck("vacant",empty,12) && !UMSF50_CellCheck("vacant",other,12);
    error="";
}
reset && !UMSF50_CellSave("vacant",-9,12) && error.includes("Unknown image cell")
""")
print("PASS shared image cells retain exact empty values through future creation x100")

# Carry a real wait worker through field generation, then corrupt each phase.
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate
from ums_scenario.waits import wait_worker
from ums_scenario.verification.image_cells import verify
from ums_scenario.parser.lexer import tokens, pairs

body = """
    int lv_cell;
    // Variable Initialization
    lv_cell=2;
    // Actions
    if (!runActions) {return true;}
    DialogCreate(300,100,c_anchorCenter,0,0,true);
    Wait(0.0,c_timeGame);
    gv_page=DialogLastCreated();
    DialogControlCreate(gv_page,c_triggerControlTypeImage);
    Wait(0.0,c_timeGame);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,0);
    gv_images[lv_cell]=DialogControlLastCreated();
    DialogControlSetSize(gv_images[lv_cell],PlayerGroupAll(),300,40);
    return true;
"""
author = """
int gv_page;
int[5] gv_images;
trigger gt_open;
bool gt_open_Func(bool testConds,bool runActions){
""" + body + """
}
void gt_open_Init(){
    gt_open=TriggerCreate("gt_open_Func");
    TriggerAddEventMapInit(gt_open);
}
void InitTriggers(){gt_open_Init();}
void InitMap(){InitTriggers();}
"""
scripts = ScriptState()
worker = wait_worker("gt_open",body,1,author,staging={},staged_bindings=scripts.staged_bindings)[0]
generated, report = generate(author,(),(),expanded=True,transformed=worker,scripts=scripts)
assert "ImageCell50\tControl\tgv_images[i0]\t2\tgv_page" in report
assert not index(generated)["errors"]


def check(code):
    stream = list(tokens(code))
    verify(stream,pairs(stream),report.splitlines(),packed=False)


check(generated)
for phase in ("true", "false"):
    journal = f"UMSX_Control(k,gv_images[i0],{phase})"
    assert journal in generated
    try:
        check(generated.replace(journal, "Lost()"))
    except ValueError:
        continue
    raise AssertionError("missing image property journal accepted")
for call in ("CellSave(k,", "CellRestore(k,", "CellRecord(\"", "CellCheck(\"", "CellOwned(int"):
    try:
        check(generated.replace("UMSF50_"+call, "Lost"+call))
    except ValueError:
        continue
    raise AssertionError(call)
print("PASS wait worker and generated array lifecycle reject damaged capture, restore and readback")

# Use the actual seat validator for record and post-layout checks. Galaxy
# initializes local strings to empty, whereas JavaScript leaves them undefined.
install(vm,galaxy("GraphControl49").replace("string issue;", 'string issue="";'))
assert vm.eval("""
const c_maxPlayers=3,c_triggerControlTypeProgressBar=8,c_triggerControlTypeButton=1,
      c_triggerControlTypeLabel=2,c_triggerControlTypeCheckBox=3,IntToString=String,
      c_playerTypeUser=1,c_playerStatusActive=1;
function PlayerType(){return 1}
function PlayerStatus(){return 1}
function UMS_GetMappedPlayer(p){return 3-p}
function UMSX_FadePayload(){return true}
function UMSX_ControlPayload(){return true}
function UMS_LoadString(k){return bank.get(k)||""}
let art=new Map();
function DataTableValueExists(_,k){return art.has(k)}
function DataTableGetString(_,k){return k==="UMS.VerifyError"?error:art.get(k)}
error="";
bank.set("X2Seats48",7);
for(let seat=1;seat<=2;seat++){
    let key="X2u"+seat;
    bank.set(key+"Type",8);bank.set(key+"Flags",10);bank.set(key+"full",1);
    bank.set(key+"HasW",true);bank.set(key+"pos","left");
    bank.set(key+"HasImage",true);bank.set(key+"Image","art"+seat);
    art.set("UMS.ui."+gv_images[2]+"."+(3-seat)+"Image","art"+seat);
}
const checkCell=()=>UMSF50_CellCheck("X2",gv_images[2],11);
UMSF50_CellRecord("X2","left") && checkCell()
""")
assert vm.eval('bank.set("X2u2Flags",0);!UMSF50_CellRecord("X2","left")')
assert vm.eval('error="";bank.set("X2u2Flags",10);bank.set("X2u2Image","wrong");!checkCell() && error.includes("image")')
print("PASS remapped seats reject missing flags and stale artwork")

from ums_scenario.compiler.image_cells import order_rows
from ums_scenario.presentation import binding_key

# A single array loop must land between both sets of sibling constructors.
orders = {"left": ("a", "items[i0]", "b"), "right": ("c", "items[i0]", "d")}
rows = [(name, "Control", []) for name in ("items[i0]", "x", "a", "b", "c", "d")]
sorted_names = [r[0] for r in order_rows(rows,orders)]
assert sorted_names[1] == "x"
for earlier, array, later in orders.values():
    assert sorted_names.index(earlier) < sorted_names.index(array) < sorted_names.index(later)
assert vm.eval("""
bank.set('laterChild',1);
let vacant=UMSF50_CellOrder('earlier','later');
bank.set('laterChild',2);
let gap=UMSF50_CellOrder('earlier','later');
bank.set('earlierChild',2);
vacant && !gap && UMSF50_CellOrder('earlier','later')
""")

# Put the array first in declarations, but in the middle of the worker.
begin = body.index("    DialogControlCreate(")
end = body.index("    return true;", begin)
before = body[begin:end].replace("gv_images[lv_cell]", "gv_back")
after = body[begin:end].replace("gv_images[lv_cell]", "gv_front")
ordered_body = body[:begin] + before + body[begin:end] + after + body[end:]
ordered_source = author.replace(body,ordered_body).replace(
    "int[5] gv_images;", "int[5] gv_images; int gv_back; int gv_front;")
scripts = ScriptState()
worker = wait_worker("gt_open",ordered_body,1,ordered_source,staging={},staged_bindings=scripts.staged_bindings)[0]
generated, report = generate(ordered_source,(),(),expanded=True,transformed=worker,scripts=scripts)
assert "ImageOrder50\tDialog\tgv_page\t1\tgv_back,gv_images[i0],gv_front" in report
assert "ImageArray50\tControl\tgv_images[i0]\t5\t0" in report
assert "Supported\tControl\tgv_images[i0]\tStaged image array" in report
check(generated)
start = generated.index("void UMS_AutoPrepareFields()")
front = binding_key("gv_front","Control")
back = binding_key("gv_back","Control")
for broken in (generated[:start]+generated[start:].replace(front,"TEMP").replace(back,front).replace("TEMP",back),
               generated.replace('UMSF50_CellOrder("', 'Lost("')):
    try:
        check(broken)
    except ValueError:
        continue
    raise AssertionError("incorrect sibling order accepted")
print("PASS shared array order, missing predecessor, reordered Galaxy and deleted preflight")
for damaged in (report.replace("ImageOrder50", "Lost"),
                report.replace("gv_back,gv_images[i0],gv_front","gv_back,gv_images[i0]")):
    stream = list(tokens(generated))
    try:
        verify(stream, pairs(stream), damaged.splitlines(), packed=False)
    except ValueError:
        continue
    raise AssertionError("incomplete image order accepted")
print("PASS deleted order record and missing sibling rejected")


from ums_scenario.compiler.pending_ui import emit_staging, index_checks

plans = scripts.staged_bindings.staged_images
workers = {1:(None,worker,None,None)}
validation = "bool UMSW_Validate(){"+ "".join(index_checks(plans,workers)) + "return true;}"
bundle = generated + "\n" + worker + "\n" + emit_staging(plans,workers) + "\n" + validation


def check_bundle(code):
    stream = list(tokens(code))
    verify(stream,pairs(stream),report.splitlines())


check_bundle(bundle)
# Adjacent names can never stand in for one identifier in the packed script.
for original, damaged in (("uwDataint1[i]!=2", "uwData int1[i]!=2"),
                          ("gv_images[lv_cell]=uwHandoffNew", "gv_images[lv_cell]=uwHandoff New")):
    assert original in bundle
    try:
        check_bundle(bundle.replace(original, damaged))
    except ValueError:
        continue
    raise AssertionError("split identifier passed image validation")
for needle in ("destination!=2", "uwDataint1[i]!=2", "gv_images[lv_cell]=uwHandoffNew",
               "uwHandoff[uwSlot]=uwHandoffNew", "uwHandoffNew=uwHandoff[uwSlot]"):
    assert needle in bundle
    try:
        check_bundle(bundle.replace(needle,"Lost"))
    except ValueError:
        continue
    raise AssertionError("incorrect worker accepted "+needle)
print("PASS worker, replay constructor, bank guard and damaged destinations")


# Empty slots are implicit only for a complete initializer and closed owners.
from ums_scenario.frontend.recovery_ast import _worker_parser, _parser_input
from ums_scenario.compiler.image_cells import idle_guard
import json

parser, _ = _worker_parser()
plan = json.dumps([["gv_images",[5,[["gv_page","gt_open_Func"]]]]])
def proof(text):
    return json.loads(parser.get("umsImageCellDefaults")(_parser_input(text),plan))

loop = """void InitGlobals(){
    int j;
    for(j=0;j<=4;j+=1){gv_images[j]=c_invalidDialogControlId;}
}
"""
initialized = ordered_source.replace("void InitMap(){",loop+"void InitMap(){InitGlobals();")
assert proof(ordered_source)==[["gv_images","0"]]
assert proof(initialized)==[["gv_images","c_invalidDialogControlId"]]
for broken in (initialized.replace("j<=4","j<4"), initialized.replace("j+=1","j+=2"),
               initialized.replace("gv_images[j]","gv_images[2]"),
               initialized+"void Other(){Unknown(gv_page);}",
               initialized+"void Other(){DialogDestroy(gv_page);}",
               initialized+"void Other(){DialogDestroyAll();}"):
    assert not proof(broken)
print("PASS AST rejects incomplete array defaults, destroyed or escaped parent windows")

for empty in ("0","c_invalidDialogControlId"):
    for saving in (True,False):
        guard = idle_guard(cells,path,path,empty,saving)
        vm.eval("function scanIdle(){for(let i0=0;i0<5;i0++){"+guard+"}return true;}")
        vm.eval("gv_images[0]=gv_images[1]=gv_images[4]="+empty+";error='';")
        assert vm.eval("scanIdle() && !error")
        assert vm.eval("gv_images[4]=71; !scanIdle() && error.includes('Unexpected image slot')")
print("PASS unexpected live IDs rejected on capture and readback for both empty sentinels")

for damaged in (bundle.replace("i0!=2 && gv_images[i0]", "i0!=3 && gv_images[i0]",1),
                bundle.replace('Unexpected image slot','changed'),
                bundle.replace('i0<5','i0<4')):
    assert damaged!=bundle
    try:
        check_bundle(damaged)
    except ValueError:
        continue
    raise AssertionError("altered idle image guard accepted")
print("PASS packed image guards reject slot substitution and shortened loops")

# Before the parent is published, loading a checkpoint must retire the
# later window without touching another window's slot in the same array.
from ums_scenario.verification.private_windows import verify as check_windows

full = initialized.replace("int j;", """
    int j;
    gv_page=c_invalidDialogId;
    gv_back=c_invalidDialogControlId;
    gv_front=c_invalidDialogControlId;
""")
scripts = ScriptState()
worker = wait_worker("gt_open",ordered_body,1,full,staging={},staged_bindings=scripts.staged_bindings)[0]
generated, report = generate(full,(),(),expanded=True,transformed=worker,scripts=scripts)
assert "ImageWindow50\tDialog\tgv_page\tgv_images[i0]\t2" in report
def verify_page(text, inventory):
    stream = list(tokens(text))
    check_windows([t.text for t in stream],pairs(stream),inventory.splitlines())

verify_page(generated, report)
release = "UMSX_Retire"+binding_key("gv_page","Dialog")
start = generated.index("void "+release+"(")
stop = generated.index("\n}",start)+2
retire = generated[start:stop]
assert "gv_images[2]" in retire
for text, inventory in (
        (generated.replace(retire,retire.replace("gv_images[2]","gv_images[3]")),report),
        (generated.replace("UMSF50_ImageWindow(k,gv_page)","DialogLastCreated()"),report),
        (generated,report.replace("ImageWindow50","Lost")),
        (generated,report.replace("ImageArray50","Lost"))):
    try:
        verify_page(text,inventory)
    except ValueError:
        continue
    raise AssertionError("Corrupt staged window passed")
print("PASS parent factory, exact shared slot and ownership proof")

page_vm = quickjs.Context()
install(page_vm,retire)
install(page_vm,galaxy("ImageWindow50"))
page_vm.eval("""
const c_invalidDialogControlId=-1, c_invalidDialogId=-1;
let gv_page,gv_back,gv_front,gv_images=[0,0,-1,88,0], owners=new Map([[88,22]]);
let failure="",allocations=0,life=2;
function UMS_LoadInt(){return life}
function UMSF49_ResolveWindow(){allocations++;return 11}
function DataTableSetString(_,k,v){failure=v}
function UMS_RegisterControl(){}
function UMS_RegisterDialog(){}
function UMSL47_ForgetControl(id){owners.delete(id)}
function DialogControlGetDialog(id){return owners.get(id)}
function UMSX_DialogDestroy(id){
    if(id!==11 || [...owners.values()].includes(id))throw Error("partial release");
}
for(let cycle=0;cycle<100;cycle++){
    gv_page=UMSF50_ImageWindow("window",-1);
    gv_back=41; gv_front=43; gv_images[2]=42;
    for(let id=41;id<=43;id++)owners.set(id,11);
    owners.set(42,22);
    RELEASE();
    if(!failure || owners.size!==4 || gv_page!==11 || gv_back!==41)throw Error("foreign release");
    failure="";owners.set(42,11);
    RELEASE();
    if(failure || gv_page!==-1 || gv_back!==-1 || gv_front!==-1 || gv_images[2]!==-1 ||
       gv_images[3]!==88 || owners.size!==1 || owners.get(88)!==22)throw Error("sibling lost");
}
life=1;
if(UMSF50_ImageWindow("window",-1)!==0 || !failure || allocations!==100)throw Error("lifetime");
""".replace("RELEASE",release))
print("PASS 100 parent retirements preserve neighboring slots and reject foreign ownership before mutation")
