import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index, verify_worker
from ums_scenario.presentation import binding_key
src="""
// 🚀 preserve UTF-16 offsets
struct Menu { int window; int[3] child; };
Menu[2] gv_rows;
void Build(int player,int choice) {
    DialogCreate(Width(),80,0,0,0,false);
    gv_rows[player].window=DialogLastCreated();
    DialogControlCreate(gv_rows[player].window,1);
    gv_rows[player].child[choice]=DialogControlLastCreated();
}
void Drop(int player){DialogDestroy(gv_rows[player].window);}
"""
def prepare(source):
    files={"ui":source}
    state=scan_scripts(ET.Element("TriggerData"), "", files)
    return state,files["ui"]
state,ui=prepare(src)
code,report=generate("",[],[],expanded=True,scripts=state)

from widget_vm48 import widget_vm, install
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.widget_fades import verify_widget_fades

verify_worker(code)
assert not index(ui)["errors"]
assert state.direct_claims=={"gv_rows[].window","gv_rows[].child[]"}
key=binding_key("gv_rows[i0].child[i1]","Control")
assert f'UMSL47_Claim("{key}"+"_"+IntToString(player)+"_"+IntToString(choice),true,' in ui
stream=list(tokens(code))
assert verify_widget_fades(stream,pairs(stream),report.splitlines())==1
for expr in ("NextChoice()", "choice+1"):
    unsafe=src.replace("child[choice]", "child["+expr+"]")
    unclaimed,edited=prepare(unsafe)
    assert "gv_rows[].child[]" not in unclaimed.direct_claims
    assert edited.count(expr)==1
mixed=src.replace("void Drop", """
void Alternate(int p) {
    DialogControlCreate(gv_rows[p].window,1);
    gv_rows[p].child[NextChoice()]=DialogControlLastCreated();
}
void Drop""")
assert "gv_rows[].child[]" not in prepare(mixed)[0].direct_claims

vm=widget_vm(code)
install(vm,ui[:ui.index("struct Menu")]+ui[ui.index("void Build"):])
for name in ("UMSL47_Widget","UMS_AutoSave","UMS_AutoPrepareFields","UMSF48_WidgetFades"):
    start=code.index("void "+name+"(")
    install(vm,code[start:code.index("\n}",start)+2])
vm.eval("""
let gv_rows=[{window:0,child:[0,0,0]},{window:0,child:[0,0,0]}];
let widthCalls=0,held=[],reads=[];
function Width(){++widthCalls;return 80;}
const DialogControlCreate=libNtve_gf_CreateDialogItemImage;
function UMSX_HoldControl(id){held.push(id);}
const live=UMSL_Widget;
UMSL_Widget=(k,id,p,c,s)=>{reads.push(id);live(k,id,p,c,s)};
for(let cycle=0;cycle<100;cycle++){
    let axis=cycle%3;
    Build(0,axis);Build(1,axis);
    let id=gv_rows[0].child[axis], other=gv_rows[1].child[axis];
    table.set("UMS.fadeEnd."+other,true);
    reads=[];UMS_AutoSave();
    if(reads.length!==4)throw Error("wrong live count");
    gv_rows[0].child[axis]=other;
    held=[];reads=[];UMSF48_WidgetFades(true);UMS_AutoPrepareFields();
    if(held.join()!==String(other)||reads.length!==3||errors.length!==1)
        throw Error("wrong slot target "+[held,reads,errors]);
    errors=[];gv_rows[0].child[axis]=id;
    reads=[];UMS_AutoPrepareFields();
    if(reads.length!==4||errors.length)throw Error("missing rightful owner");
    Drop(0);Drop(1);
    seq=0;
}
if(widthCalls!==200)throw Error("repeated constructor");
""")
print("PASS indexed record claims x100 protect sparse and foreign slots and never replay computed indices")

from ums_scenario.verification.widget_claims import verify_observed_claims

assert verify_observed_claims([ui], report.splitlines()) == 2
for changed in (
    ui.replace("IntToString(choice)", "IntToString(player)"),
    ui.replace(".child[choice]", ".child[player]"),
    ui.replace(",true,UMSL47_DialogControlLastCreated()", ",false,UMSL47_DialogControlLastCreated()"),
    ui.replace("UMSL47_DialogControlLastCreated()", "DialogControlLastCreated()"),
    ui.replace(key, "unknown"),
):
    try:
        verify_observed_claims([changed], report.splitlines())
    except ValueError:
        continue
    raise AssertionError("Corrupt widget registration accepted")
print("PASS packaged claims reject wrong axis, destination, kind, constructor and missing writer")

cursor=src.replace("Menu[2] gv_rows;", "Menu[2] gv_rows; Menu gv_cursor;").replace(
    "child[choice]", "child[gv_cursor.window]")
state,edited=prepare(cursor)
assert "gv_rows[].child[]" in state.direct_claims
assert "IntToString(gv_cursor.window)" in edited
_,report=generate("",[],[],expanded=True,scripts=state)
assert verify_observed_claims([edited],report.splitlines())==2
for expr in ("GetCursor().window", "gv_rows[Next()].window"):
    rejected,edited=prepare(cursor.replace("gv_cursor.window", expr))
    assert "gv_rows[].child[]" not in rejected.direct_claims
    assert edited.count(expr)==1
print("PASS record cursors retain their full path without evaluating dynamic selectors twice")
