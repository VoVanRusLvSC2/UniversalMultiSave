"""Restore separately missing controls under the current record-owned panel."""
import quickjs

from ums_scenario.fields import dialog_families, generate
from ums_scenario.templates import Lifecycle

source = """
struct Page { int lv_window; int lv_button; };
struct Book { Page lv_page; };
Book gv_book;
void Build() {
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    gv_book.lv_page.lv_window=DialogLastCreated();
    DialogControlCreate(gv_book.lv_page.lv_window,c_triggerControlTypeButton);
    gv_book.lv_page.lv_button=DialogControlLastCreated();
    Award();
}
"""
parent = "gv_book.lv_page.lv_window"
child = "gv_book.lv_page.lv_button"
windows, children, private = dialog_families(source)
assert parent in windows and children[child][0]==parent
# A complete nested record now participates in private window retirement.
assert private == {parent: [child]}
assert parent not in dialog_families(source+"void F(){Use(gv_book.lv_page);}")[2]
assert "Award" not in children[child][1]
for bad in [
    source+"void F(){Use(gv_book);}",
    source+"void F(){Use(gv_book.lv_page);}",
    source+"void F(){Book a; gv_book=a;}",
    source+"void F(){Page p; gv_book.lv_page=p;}",
    source+"void F(){int alias;alias=gv_book.lv_page.lv_button;}",
    source+"void F(){gv_book.lv_page.lv_button=DialogControlLastCreated();}",
    source.replace("int lv_button","string lv_button"),
    source.replace("void Build()", "void Build(Book gv_book)"),
    source.replace("DialogControlCreate(gv_book.lv_page.lv_window", "Wait(1,c_timeGame); DialogControlCreate(DialogLastCreated()"),
]:
    assert child not in dialog_families(bad)[1],bad
assert child not in dialog_families(source,include_names={"gv_book"})[1]
print("PASS record control proof excludes whole-record escapes, aliases, wrong types, shadowing and lost owner")
code,report=generate(source,[],[],expanded=True,lifecycle=Lifecycle())
assert "ChildRebind" in report,report
create,load=[line.strip() for line in code.splitlines() if "UMSX_Child" in line]
assert "Award" not in create+load
vm=quickjs.Context()
vm.eval("""
let k='key', c_invalidDialogControlId=-1, c_triggerControlTypeButton=0;
let page={lv_window:1,lv_button:0},gv_book={lv_page:page};
let id=10,owner=0,live=2,loaded=0,errors=0,dropped=0;
function UMS_LoadInt(key){return live;}
function DialogControlCreate(parent,kind){owner=parent;return ++id;}
function DialogControlLastCreated(){return id;}
function DialogControlGetDialog(child){return owner;}
function UMSX_Control(key,child,save){
    if(child!==id || save || owner!==page.lv_window)throw Error("wrong child");
    loaded++;
}
function DataTableSetString(){errors++;}
function UMS_RegisterControl(){}
function UMSL47_ForgetControl(){}
function DialogControlDestroy(child){if(child!==id)throw Error("bad release");dropped++;}
"""+create.replace("void ","function ")+"function replay(){"+load+"}")
vm.eval("""for(let step=0;step<100;step++){
    page.lv_window++;live=2;replay();replay();
    live=1;replay();replay();
}""")
assert vm.eval("loaded===200 && dropped===100 && id===110 && page.lv_button===-1 && !errors")
vm.eval("live=2;page.lv_window=0;replay();")
assert vm.eval("errors===1 && id===110")
vm.eval("page.lv_window=9;page.lv_button=6;replay();")
assert vm.eval("errors===2 && loaded===200")
vm.eval("live=1;replay();live=0;replay();live=3;owner=9;replay();")
assert vm.eval("errors===5 && loaded===200 && dropped===100 && page.lv_button===6")
print("PASS generated record child replay x100, fresh parent, no duplicates, absence, missing and foreign parents")

from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_child_state, tokens, pairs

def check(script):
    stream=list(tokens(script))
    verify_child_state(stream,pairs(stream),report.splitlines())

check(code)
for mutation in ("gv_other.lv_page.lv_button", "gv_book.lv_page.lv_sibling", "gv_book.lv_button"):
    try:
        check(code.replace("UMSX_Control(k,"+child+",true)", "UMSX_Control(k,"+mutation+",true)"))
    except ValueError:
        continue
    raise AssertionError(mutation)
print("PASS packed record bindings reject changed roots, neighboring fields and shortened chains")

borrow=source+"""
void Toggle(int panel){ if(panel>0){DialogSetVisible(panel,PlayerGroupAll(),false);} }
void Close(){Toggle(gv_book.lv_page.lv_window);}
"""
assert child in dialog_families(borrow)[1]
for bad in [
    borrow.replace("DialogSetVisible(", "Capture(panel);DialogSetVisible("),
    borrow.replace("false);", "Steal(panel));"),
    borrow+"void DialogSetVisible(int id, playergroup pg, bool b){Capture(id);}",
    borrow.replace("panel>0","Escape(panel)>0"),
    borrow.replace("void Toggle(", "int Toggle("),
    borrow.replace("void Close()", "void Close(funcref<Toggle> Toggle)"),
    borrow+"void Toggle(int panel){Capture(panel);}",
    borrow+"void PlayerGroupAll(){Capture(0);}",
]:
    assert child not in dialog_families(bad)[1],bad
print("PASS visibility helper borrows a record handle only with a closed effect-free argument list")

fade=source.replace("gv_book.lv_page.lv_button=DialogControlLastCreated();",
    "DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,100.0); gv_book.lv_page.lv_button=DialogControlLastCreated();")
body=dialog_families(fade)[1][child][1]
assert "UMSX_Fade(" in body and "DialogControlFadeTransparency" not in body
assert body.index("DialogControlCreate")<body.index("UMSX_Fade(")<body.index(child+"=")
for bad in (fade.replace("0.0,100.0", "1.0,100.0"),fade.replace("0.0,100.0","Dynamic(),100.0")):
    assert child not in dialog_families(bad)[1]
print("PASS immediate fade before a record binding is journaled exactly once, timed transitions are excluded")
