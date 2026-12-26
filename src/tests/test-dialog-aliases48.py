"""Resolve function-local window handles without copying native runtime IDs."""
from widget_vm48 import install_dialog_registry, install_slot_checks, widget_vm, install
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate
source="""int[6] gv_win;
int[9] gv_item;
void Item(int kind, int owner){
    DialogControlCreate(owner,kind);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),20,40);
}
void Setup(int width){
    DialogCreate(width,20,c_anchorCenter,0,0,false);
    gv_win[1]=DialogLastCreated();
    DialogCreate(width,20,c_anchorCenter,0,0,false);
    gv_win[5]=DialogLastCreated();
}
void Build(int i){
    int local;
    local=gv_win[5];
    Item(c_triggerControlTypeButton,local);
    gv_item[i]=DialogControlLastCreated();
}
"""

def check(program, expected):
    tree = index(program)
    assert not tree["errors"]
    code, report = generate(program, [], [], expanded=True)
    links = [line.split("\t")[2:] for line in report.splitlines()
             if line.startswith("LiveOwnerCheck\t")]
    assert len(links) == len(expected) and dict(links) == expected, links
    stream = list(tokens(code))
    assert verify_live_owners(stream, pairs(stream), report.splitlines()) == len(expected)
    for child, parent in links:
        assert code.count(f"UMSF48_LiveOwner(k,{child},{parent},") == 3


expected = {"gv_item[i0]": "gv_win[5]"}
check(source, expected)
direct = source.replace("Item(c_triggerControlTypeButton,local);\n    gv_item[i]=DialogControlLastCreated();",
                        "gv_item[i]=DialogControlCreate(local,c_triggerControlTypeButton);")
assert direct != source
check(direct, expected)
check(source.replace("int local;\n    local=", "int local="), expected)
check(source.replace("int local;", "int local=c_invalidDialogId;"), expected)

# Multiple fixed windows may share a declaration. Match the exact creation
# site, never the first slot or the loop variable in the child field.
fixed = source.replace("void Setup(int width){","void Setup(int width,int i){").replace(
    "}\nvoid Build(int i){\n    int local;\n    local=gv_win[5];", "").replace(
    "Item(c_triggerControlTypeButton,local);","Item(c_triggerControlTypeButton,DialogLastCreated());")
check(fixed, expected)
check(fixed.replace("gv_win[5]=", "gv_win[2]="), {"gv_item[i0]":"gv_win[2]"})
check(fixed.replace("gv_win[1]=", "gv_win[5]="), {})
check(fixed.replace("gv_win[1]=", "gv_win[i]="), {})
check(fixed.replace("    Item(", "    Wait(1,c_timeGame); Item("), {})

# The same local name inside two different scopes must not merge two parents.
second = source[source.index("void Build"):].replace("Build", "Other").replace(
    "gv_item", "gv_other").replace("[5]", "[1]")
check(source+"int[9] gv_other;\n"+second, {**expected, "gv_other[i0]": "gv_win[1]"})
check(source+second.replace("gv_other", "gv_item"), {})

for invalid in (
    source.replace("local=gv_win[5];", "if(i>2){local=gv_win[5];}"),
    source.replace("local=gv_win[5];", "local=gv_win[i];"),
    source.replace("local=gv_win[5];", "local=gv_win[5];local+=1;"),
    source.replace("local=gv_win[5];", "local=gv_win[5];if(i>2){local=gv_win[1];}"),
    source.replace("gv_win[5]", "gv_win[6]"),
    source.replace("gv_win[1]=", "gv_win[5]="),
    source.replace("gv_win[1]=", "gv_win[width]="),
    source.replace("int local;", "int local;int[6] gv_win;"),
    source.replace("local=gv_win[5];", "local=Other();"),
):
    check(invalid, {})

# A local may also take the same LastCreated result as a named global.
scalar = source.replace("int[6] gv_win;", "int gv_win;").replace(
    "    gv_win[1]=DialogLastCreated();", "").replace("gv_win[5]","gv_win")
single = {"gv_item[i0]": "gv_win"}
check(scalar, single)
same_site = scalar.replace("void Setup(int width){","void Setup(int width,int i){ int local;").replace(
    "}\nvoid Build(int i){\n    int local;\n    local=gv_win;", "    local=DialogLastCreated();")
check("// 🪐\n"+same_site, single)
check(same_site.replace("local=DialogLastCreated();","Wait(1,c_timeGame);local=DialogLastCreated();"), {})
print("PASS scoped dialog aliases, literal window cells, Unicode, dominance and ambiguous writers")

# Exercise the generated passes across sessions, including a build with
# identical declarations but a different literal parent. Native controls
# have fresh IDs, so the guard must compare current slots, not old handles.
def passes(program):
    code, _ = generate(program, [], [], expanded=True)
    for symbol in ("UMSF49_ResolveWindow","UMSF48_SaveRaw", "UMSF48_CheckRaw", "UMSF48_PrepareRaw", "UMSF48_LiveOwner", "UMS_AutoSave", "UMS_AutoPrepareFields", "UMS_AutoCheckFields"):
        start = code.index(" "+symbol+"(")
        start = code.rfind("\n", 0, start)+1
        yield code[start:code.index("\n}",start)+2]


vm = widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
install_dialog_registry(vm)
install_slot_checks(vm)
vm.eval("""
let gv_win=[0,12,0,0,0,23],gv_item=[0,42,0,0,0,0,0,0,0];
let clicks=0, applied=0, kind=2;
const c_invalidDialogControlId=0,c_triggerControlTypeButton=2;
function DialogControlGetType(id){if(!pictures.has(id))throw Error("dead handle");return kind}
function UMS_RegisterControl(key,id){UMSX_Key(key,0,id)}
function UMSX_DialogControlCreate(panel,type){
 if(panel!==77 || type!==2)throw Error("wrong factory");
 pictures.set(++seq,panel);return seq
}
pictures.set(42,23);engine.add(23);engine.add(77);
reverse.set("existing",42);
function UMS_LoadString(k){return bank.get(k)}
function UMSX_Control(key,id,save){
 if(save)bank.set(key+"Seats48",1);
 if(save)bank.set(key,clicks);else {applied++;clicks=bank.get(key)}
}
function check(v){if(!v)throw Error("alias restoration")}
""")
for body in passes(source):
    install(vm, body)
vm.eval("""
clicks=7;UMS_AutoSave();captureWindows();check(samples===1);clicks=10;
gv_win[5]=77;gv_item[1]=99;pictures.clear();pictures.set(99,77);
""")
for body in passes(source.replace("local=gv_win[5]", "local=gv_win[1]")):
    install(vm, body)
vm.eval("""
check(!UMS_AutoCheckFields(false,true));
check(errors.pop()[1]==="Incompatible map field layout" && applied===0);
""")
for body in passes(source.replace("local", "cache")):
    install(vm, body)
vm.eval("""
check(UMS_AutoCheckFields(false,true));
UMS_AutoPrepareFields();check(applied===1 && clicks===7);
pictures.set(99,12);clicks=10;
check(!UMS_AutoCheckFields(false,true) && errors.pop()[0]==="UMS.Block");
UMS_AutoPrepareFields();
check(errors.pop()[0]==="UMS.VerifyError" && applied===1 && clicks===10);
""")
print("PASS changed owner invalidates the schema, renamed locals and fresh handles remain compatible")

# Roll back a future creation, then restore a missing saved child on a
# surviving window. A bad marker or a different type must stop preflight.
vm.eval("""
pictures.set(99,77);gv_item[1]=0;bank.clear();UMS_AutoSave();captureWindows();
gv_item[1]=99;kind=3;check(!UMS_AutoCheckFields(false,true));
check(errors.pop()[0]==="UMS.Block" && pictures.has(99));
kind=2;check(UMS_AutoCheckFields(false,true));
UMS_AutoPrepareFields();UMS_AutoPrepareFields();
check(!pictures.has(99) && releases===1 && gv_item[1]===0);
pictures.set(101,77);reverse.set("existing",101);gv_item[1]=101;clicks=23;UMS_AutoSave();captureWindows();
pictures.delete(101);gv_item[1]=0;clicks=0;
let savedDialog=[...bank.keys()].find(k=>k.startsWith("dialog_") && k.endsWith("_5"));
let previous=bank.get(savedDialog);
check(previous && bank.delete(savedDialog));
// Corruption must fail even while the old dialog remains in the world.
check(!UMS_AutoCheckFields(false,true) && errors.pop()[0]==="UMS.Block" && gv_win[5]===77);
gv_win[5]=0;check(!UMS_AutoCheckFields(false,true));gv_win[5]=77;
bank.set(savedDialog,previous);
check(errors.pop()[0]==="UMS.Block" && UMS_AutoCheckFields(false,true));
UMS_AutoPrepareFields();UMS_AutoPrepareFields();
check(seq===1 && gv_item[1]===1 && pictures.get(1)===77 && clicks===23);
check([...reverse.values()].includes(1));
let marker=[...bank.keys()].find(k=>k.endsWith("Raw48") && bank.get(k)>1);
check(bank.delete(marker));check(!UMS_AutoCheckFields(false,true));
check(errors.pop()[0]==="UMS.Block" && !errors.length && pictures.has(1));
""")


def native(program):
    code, report = generate(program, [], [], expanded=True)
    return "LiveControl48"+chr(9) in report


assert native(source)
wrapper = source.replace("void Setup", "void Wrap(int p,int t){Item(t,p);} void Setup").replace(
    "Item(c_triggerControlTypeButton,local)", "Wrap(local,c_triggerControlTypeButton)")
assert native(wrapper)
assert not native(source.replace("c_triggerControlTypeButton", "i"))
assert not native(source.replace("gv_item[i]=", "local=DialogControlLastCreated();gv_item[i]="))
assert not native(source+"void Capture(){TriggerAddEventDialogControl(t,1,gv_item[2],0);}")
copied = source+"int gv_copy;void Copy(){gv_copy=gv_item[2];}"
copy_code, copy_report = generate(copied, [], [], expanded=True)
assert native(copied) and "SelectionBinding48\tgv_copy\tgv_item[i0]" in copy_report
assert "UMSF48_Selected" in copy_code and "gv_copy=gv_item[slot0];" in copy_code
assert not native(copied+"void Export(){Publish(gv_copy);}")
code, report = generate(source, [], [], expanded=True)
broken = code.replace("UMSF48_PrepareRaw(k,gv_item[i0]", "UMSF48_PrepareRaw(k,gv_item[0]")
stream = list(tokens(broken))
try:
    verify_live_owners(stream, pairs(stream), report.splitlines())
except ValueError as exc:
    assert "Wrong native control" in str(exc)
else:
    raise AssertionError("incorrect restore slot accepted")
print("PASS native control lifecycle, missing records, aliases and packed slot validation")

# The position pass runs after both the refresh of all parent keys and
# the queued placement replay. Check the packed contract independently.
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_stock_panels
stream = list(tokens(code))
assert verify_stock_panels(stream, pairs(stream), report.splitlines()) == 1
for fragment in ("UMSX_StockPosition47(gv_item[i0]);", "UMSX_EndLayout();",
                 "UMSX_CheckStock47(k,gv_item[i0]);", "StockPosition"):
    altered = list(tokens(code.replace(fragment, ""))) if fragment != "StockPosition" else stream
    rows = report.replace(fragment, "").splitlines() if fragment == "StockPosition" else report.splitlines()
    try:
        verify_stock_panels(altered, pairs(altered), rows)
    except ValueError:
        continue
    raise AssertionError(fragment)
print("PASS native placement requires sampling, deferred drain, readback and matching manifest")

# Disjoint literal writers may share a single indexed binding. Do not
# silently pick one writer when types, bounds, or coordinates disagree.
second_item = "Item(c_triggerControlTypeButton,local);gv_item[3]=DialogControlLastCreated();"
family = source.replace("gv_item[i]=DialogControlLastCreated();",
                        "gv_item[2]=DialogControlLastCreated();" + second_item)
assert native(family)
for cell in ("2", "i", "9", "i+1"):
    assert not native(family.replace("gv_item[3]", f"gv_item[{cell}]"))
assert not native(family.replace(second_item, second_item.replace("Button","Image")))
matrix = family.replace("int[9] gv_item", "int[2][9] gv_item").replace("gv_item[", "gv_item[0][")
assert native(matrix)
assert native(matrix.replace("[0][3]", "[1][2]"))
assert not native(matrix.replace("[0][3]", "[2][3]"))
assert not native(matrix.replace("[0][3]", "[0][2]"))
print("PASS native control families require distinct in-bounds indices and uniform types")

assert native(direct)
assert native(source.replace("Item(c_triggerControlTypeButton,local);",
                             "DialogControlCreate(local,c_triggerControlTypeButton);"))
shared = direct+"int gv_shared;void Pass(){gv_shared=gv_item[2];}"
assert native(shared) and "SelectionBinding48\tgv_shared\tgv_item[i0]" in generate(shared, [], [], expanded=True)[1]
assert not native(shared+"void Other(){gv_shared=OtherControl();}")
assert not native(direct.replace("Button);", "Button);local=DialogControlLastCreated();"))
assert not native(source.replace("gv_item[i]=DialogControlLastCreated();",
                                 "gv_item[i]=DialogControlLastCreated();Item(DialogControlLastCreated(),local);"))
print("PASS direct constructor returns, LastCreated handoff and alias rejection")

for old in ("gv_item[i0]=UMSF48_PrepareRaw", "UMSX_Control(k,gv_item[i0],false)",
            "gv_item[i0]>0) { UMSX_Control(k,gv_item[i0],false)"):
    damaged = code.replace(old, old.replace("i0", "0", 1))
    assert damaged != code
    stream = list(tokens(damaged))
    try:
        verify_live_owners(stream, pairs(stream), report.splitlines())
    except ValueError as exc:
        assert "Wrong native" in str(exc)
    else:
        raise AssertionError("incorrect native destination accepted")
print("PASS native restore assignment, condition and property target must match")

# Queries in player-loop bounds preserve the outer window. Calls nested
# in their arguments and repeated on the back edge must be checked too.
from ums_scenario.catalog.dialog_effects import owner_arities
assert owner_arities({"PlayerGroupCount":["int","int"]}) == []
assert owner_arities({"PlayerGroupCount":["int","playergroup"]}) == [["PlayerGroupCount",1]]
anchor = "Item(c_triggerControlTypeButton,DialogLastCreated());"
loop = fixed.replace(anchor, """DialogSetTitle(DialogLastCreated(),StringToText("Shop"));
    while(i<PlayerGroupCount(PlayerGroupActive())){
        i=PlayerGroupNextPlayer(PlayerGroupActive(),i);
        """ + anchor).replace("gv_item[i]=DialogControlLastCreated();",
                              "gv_item[i]=DialogControlLastCreated();}")
check(loop, expected)
for bad in (
    loop.replace("PlayerGroupActive()", "UnknownGroup()"),
    loop.replace("PlayerGroupActive()", "PlayerGroupActive(i)"),
    loop.replace("PlayerGroupActive(),i", "PlayerGroupActive(),Next()"),
    loop.replace("Created();}", "Created();Wait(1,c_timeGame);}"),
    loop.replace("Created();}", "Created();DialogCreate(1,1,c_anchorTop,0,0,false);}"),
    loop + "int PlayerGroupCount(playergroup g){DialogCreate(1,1,c_anchorTop,0,0,false);return 1;}",
):
    check(bad, {})
print("PASS SDK owner effects preserve player loops, reject shadowing, nested effects and back-edge writes")

# A redundant write of the same handle does not allocate another window.
# Keep both claims for lifetime tracking, but resolve the owner by constructor.
repeat = fixed.replace(anchor, """DialogControlCreate(DialogLastCreated(),c_triggerControlTypePulldown);
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);
    gv_win[5]=DialogLastCreated();
    """ + anchor)
check(repeat, expected)
setup = """DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringToText("Entry"));
    DialogControlSelectItem(DialogControlLastCreated(),PlayerGroupAll(),1);
    """
menu = repeat.replace(anchor,setup + anchor)
check(menu, expected)
for unsafe in (
    repeat.replace(anchor, "gv_win[2]=DialogLastCreated();"+anchor),
    repeat.replace("    DialogControlCreate(DialogLastCreated()", "    DialogCreate(1,2,3,4,5,false);DialogControlCreate(DialogLastCreated()"),
    menu.replace("PlayerGroupAll(),1);","PlayerGroupAll(),Unknown());"),
    menu.replace("PlayerGroupAll(),1);","PlayerGroupAll());"),
    menu + "void DialogControlSelectItem(int c,playergroup pg,int i){Wait(1,c_timeGame);}",
):
    check(unsafe, {})
print("PASS repeated same-cell owner across list setup, conflicting windows, aliases and unproven calls")

# A helper stores a named window inside its body. The caller uses the same
# implicit window to create a child. Only the child allocation may be replayed.
helper = """int gv_host;
int[9] gv_item;
void CreatePanel(int width) {
    DialogCreate(width,20,c_anchorCenter,0,0,false);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    gv_host=DialogLastCreated();
}
void Build(int i) {
    CreatePanel(i);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    gv_item[i]=DialogControlLastCreated();
}
"""
check(helper, {"gv_item[i0]":"gv_host"})
assert native(helper)
for invalid in (
    helper.replace("CreatePanel(i);","CreatePanel();"),
    helper.replace("CreatePanel(i);","if(i>1){CreatePanel(i);}"),
    helper.replace("CreatePanel(i);","CreatePanel(i);Wait(1,c_timeGame);"),
    helper.replace("gv_host=DialogLastCreated();","gv_host=DialogLastCreated();DialogCreate(5,2,0,0,0,false);"),
    helper.replace("gv_host=DialogLastCreated();","if(width>2){return;}gv_host=DialogLastCreated();"),
    helper.replace("PlayerGroupAll()", "UnknownGroup()"),
    helper.replace("int width", "int gv_host").replace("width,20","gv_host,20"),
):
    check(invalid, {})
print("PASS caller uses a named helper window only after unconditional creation and publication")

# Run both inferred links through the same save/check/prepare implementation.
# A missing child must be allocated once, even when prepare runs twice.
vm.eval("let gv_host=77;")
for program in (menu, helper):
    for body in passes(program):
        install(vm, body)
    vm.eval("""
    for(let n=0;n<100;n++){
        const initial=seq;
        bank.clear();pictures.clear();reverse.clear();gv_item.fill(0);
        gv_win[5]=gv_host=23;
        gv_item[1]=501;pictures.set(501,23);reverse.set("existing",501);clicks=n;
        UMS_AutoSave();captureWindows();
        gv_win[5]=gv_host=77;
        clicks=-1;pictures.clear();gv_item[1]=0;
        check(UMS_AutoCheckFields(false,true));
        UMS_AutoPrepareFields();UMS_AutoPrepareFields();
        check(seq===initial+1 && pictures.size===1 && pictures.get(gv_item[1])===77);
        check(clicks===n && !errors.length);
    }
    """)
print("PASS repeated and helper owner recovery x200 with changed parent ID and idempotent child repair")
