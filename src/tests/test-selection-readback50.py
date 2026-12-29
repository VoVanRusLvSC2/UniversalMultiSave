"""Verify durable selection routes through both graph and generated readback."""
import re
import quickjs

from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key
from ums_scenario.verification.selections import verify_selections
from widget_vm48 import install

source = """
int[4] gv_host;
int[4][3] gv_item;
int[3] gv_selected;
void Create(int w){DialogCreate(w,100,c_anchorTop,0,0,false);}
void Build(int i,int j){
    Create(77);
    gv_host[i]=DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(gv_host[i],100,30,c_anchorCenter,0,0,StringToText(""),StringToText(""),"");
    gv_item[i][j]=DialogControlLastCreated();
}
void Pick(int i,int j,int seat){
    gv_selected[seat]=gv_item[i][j];
    DialogControlSetVisible(gv_selected[seat],PlayerGroupAll(),false);
}
"""
code,report=generate(source,[],[],expanded=True)
assert "SelectionReadback50" in report, report[:900]
assert "Supported\tControl\tgv_selected[i0]" in report
assert "DialogControlSetVisible" in next(r for r in report.splitlines() if r.startswith("GraphControl49"))
assert not index(code)["errors"]

def verify(script, inventory):
    stream=list(tokens(script))
    assert verify_selections(stream,pairs(stream),inventory.splitlines())==1

verify(code,report)
for script, inventory in (
        (code.replace("scanSlot<=12","scanSlot<12"),report),
        (code.replace("DialogControlGetDialog(child)!=parent","DialogControlGetDialog(child)!=child"),report),
        (code.replace("UMSF48_CheckSelection(k,", "UMSF48_Check Selection(k,"),report),
        (code,report.replace("SelectionUse50\tControl", "SelectionUse50\tDialog")),
        (code.replace("if (!UMSF50_Selection","if (UMSF50_Selection"),report),
        (code,report.replace("SelectionReadback50","Missing")),
        (code,report.replace("SelectionBinding48","Missing")),
        (code,report.replace("GraphControl49","Missing"))):
    assert (script,inventory)!=(code,report)
    try:
        verify(script,inventory)
    except ValueError:
        continue
    raise AssertionError("Corrupt selection proof accepted")

for extra in ("Opaque(gv_selected[seat]);","gv_selected[seat]=9;",
              "DialogControlDestroy(gv_selected[seat]);","Other(gv_item[i][j]);"):
    modified=source.replace("    DialogControlSetVisible", "    "+extra+" DialogControlSetVisible")
    assert "SelectionReadback50" not in generate(modified,[],[],expanded=True)[1],extra

raw = re.sub(r"libNtve_gf_CreateDialogItemButton\(.*?;", "DialogControlCreate(gv_host[i],c_triggerControlTypeButton);",source)
assert raw!=source and "SelectionReadback50" not in generate(raw,[],[],expanded=True)[1]

key=binding_key("gv_selected[i0]", "Control")
name="UMSF50_Selection"+key
start=code.index("bool "+name)
helper=code[start:code.index("\n}",start)+2]
helper=re.sub(r"p=p/(\d+);",r"p=Math.floor(p/\1);",helper)
vm=quickjs.Context()
install(vm,helper)
vm.eval("""
let gv_host=[11,22,33,44],gv_item=Array.from({length:4},()=>[0,0,0]),gv_selected=[0,0,0];
let c_invalidDialogControlId=0, IntToString=String;
let keys=new Map(), prefix="@@_";
function UMS_LoadInt(key){return keys.get(key)??0;}
function UMSF48_SelectionOwner(key,item,parent){return parent===22;}
keys.set(prefix+'0Alias',1);keys.set(prefix+'1Alias',5);keys.set(prefix+'2Alias',1);
keys.set(prefix+'1Peer4',6);keys.set(prefix+'1Peer6',-1);
for(let id=1;id<=100;id++){
    gv_selected[1]=gv_item[1][0]=gv_item[1][2]=id;
    if(!CHECK())throw Error("new native identity");
    gv_item[0][1]=id;
    if(CHECK())throw Error("future peer");
    gv_item[0][1]=0;
    gv_selected[2]=id;
    if(CHECK())throw Error("vacant seat");
    gv_selected[2]=0;
    gv_item[1][2]=0;
    if(CHECK())throw Error("missing peer");
}
""".replace("@@",key).replace("CHECK",name))
print("PASS 100 selection rebinds, reads through aliases, future and missing peers, tampered checks")
