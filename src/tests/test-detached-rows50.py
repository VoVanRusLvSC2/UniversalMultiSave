"""Restore detached rows by slot without replaying the source worker."""
from pathlib import Path
from xml.etree import ElementTree

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.registered_controls import verify
from widget_vm48 import widget_vm, install

source = """
int gv_host;
int[5] gv_cells;
void Open(){
    int x;
    int y;
    int slot;
    int i;
    const int limit=4;
    DialogCreate(600,180,c_anchorBottom,0,0,true);
    gv_host=DialogLastCreated();
    Wait(1.0,1);
    x=-100;
    y=-80;
    slot=1;
    for(i=1;i<=limit;i+=1){
        libNtve_gf_CreateDialogItemLabel(gv_host,60,60,c_anchorLeft,x,y,StringToText(""),Color(100,100,100),false,2.0);
        gv_cells[slot]=DialogControlLastCreated();
        y=(y+30);
        slot=(slot+1);
    }
}
void Close(){DialogDestroy(gv_host);}
"""


def compile_row(src):
    files = {Path("row.galaxy"): src}
    state = scan_scripts(ElementTree.fromstring("<TriggerData><Root/></TriggerData>"), "", files)
    code, report = generate("", [], [], expanded=True, scripts=state, index_controls=True)
    return code, report, next(iter(files.values()))


code, report, hud = compile_row(source)
assert "LoopRepair50\tControl\tgv_cells[i0]\tgv_host\t1\t5" in report, report
assert "RegisteredControl49\tControl\tgv_cells[i0]" in report, report
stream = list(tokens(code))
verify(stream, pairs(stream), report.splitlines())
for old, new in [
    ("slot+1", "slot+2"), ("y+30", "y+Next()"), ("x=-100", "x=Next()"),
    ("limit=4", "limit=5"), ("int[5]", "int[4]"), ("const int", "int"),
    ("i+=1", "i+=2"), ("slot=1;", "slot=1;Unknown();"),
    ("y=(y+30);", "y=(y+30);Award();"), ("gv_cells[slot]", "gv_cells[i+1]"),
]:
    assert "LoopRepair50" not in compile_row(source.replace(old, new))[1], old

code = code.replace("const int limit=4;", "int limit=4;")
vm = widget_vm(code)
vm.eval("""
let gv_host=0,gv_cells=Array(5).fill(0),coords=new Map(),waits=0;
const c_anchorBottom=1,c_anchorLeft=2;
function Wait(){waits++}
function libNtve_gf_CreateDialogItemLabel(parent,w,h,anchor,x,y){
    const id=libNtve_gf_CreateDialogItemImage(parent);
    coords.set(id,[x,y]);
    return id;
}
""")
install(vm,hud[:hud.index("int gv_host;")]+hud[hud.index("void Open"):].replace("const int limit=4;","int limit=4;"))
install(vm,Path("ums_scenario/galaxy/ObservedWidget.galaxy").read_text(encoding="utf-8-sig"))
install(vm,code[code.index("void UMSX_Scalar"):code.index("void UMSL47_ForgetControl")])
install(vm,code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
install(vm,code[code.index("void UMS_AutoPrepareFields"):code.index("void UMS_BindScenario")])
vm.eval("""
Open();
UMS_AutoSave();
for(let cycle=0;cycle<100;cycle++){
    let i=1+cycle%4;
    if(cycle%5===0) Close(); else UMSL47_DialogControlDestroy(gv_cells[i]);
    UMS_AutoPrepareFields();
    UMS_AutoPrepareFields();
    if(engine.size!==1||pictures.size!==4||errors.length||waits!==1||gv_cells[0])throw Error(JSON.stringify(errors));
    for(let j=1;j<=4;j++){
        const [x,y]=coords.get(gv_cells[j]);
        if(x!==-100||y!==-80+(j-1)*30||pictures.get(gv_cells[j])!==gv_host)throw Error("bad row");
    }
}
""")
print("PASS detached rows restore exact slot coordinates across 100 child and parent repairs")
