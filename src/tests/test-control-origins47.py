"""Selection and event references are derived from complete AST writes."""
from ums_scenario.frontend.recovery_ast import control_origins, index
from ums_scenario.fields import generate

source="""
int[3][4] gv_buttons;
int[9] gv_selected;
int gv_clicked = 0;
void Pick(int p) {
    gv_buttons[0][0]=DialogControlLastCreated();
    if (p>0) { gv_selected[EventPlayer()] = (gv_buttons[
        Next(p)][0]); }
    gv_clicked = (EventDialogControl());
    stringDummy("gv_clicked = Create();");
    // gv_selected[p]=Reward();
}
"""
controls={"gv_buttons":("",[3,4]),"gv_selected":("",[9]),"gv_clicked":("",[])}
def read(extra="",external=()):
    return control_origins(source+extra,controls,external)

assert read()=={"gv_selected":"gv_buttons","gv_clicked":"EventDialogControl"},read()
for stmt in ["gv_selected[1]=Factory();","gv_selected[0]+=1;",
             "gv_selected[2]=gv_buttons[1];","int gv_buttons;"]:
    assert "gv_selected" not in read("void Other(){"+stmt+"}"),stmt
assert "gv_clicked" not in read("void F(int gv_clicked){}")
assert "gv_clicked" not in read("void F(){gv_clicked=Other();}")
assert "gv_clicked" not in read("int EventDialogControl(){return 0;}")
assert "gv_selected" not in read(external=["gv_buttons"])
assert "gv_selected" not in read("void Bad(){")
assert "gv_clicked" not in control_origins(source.replace("gv_clicked = 0","gv_clicked = Factory()"),controls)
adapter,report=generate(source,[],["gv_buttons[0][0]","gv_selected[0]","gv_clicked"],expanded=True)
assert "ControlAlias" in report and "EventToken" in report,report
assert "gv_buttons[slot0][slot1]" in adapter
assert "Next(p)" not in adapter
assert not index(adapter)["errors"]
print("PASS AST control aliases, nested indexes, click tokens, shadowing and mixed writes")

import quickjs
import re
save,restore,check=[line for line in adapter.splitlines() if 'k+"Alias"' in line]
# Galaxy divides ints with truncation.
restore=re.sub(r'p=p/(\d+);',r'p=Math.trunc(p/\1);',restore)
vm=quickjs.Context()
vm.eval("""
let k="s",i0=0,p,mask,slot0,slot1,gv_buttons,gv_selected=[0],encoded=0,issue="";
const c_invalidDialogControlId=0;
function UMS_SaveInt(_,value){encoded=value}
function UMS_LoadInt(_){return encoded}
function DataTableSetString(_,id,text){issue=id}
function save(){"""+save+"""}
function valid(){"""+check+"""return true}
function restore(){"""+restore+"""}
function buttons(base){return Array.from({length:3},(_,x)=>Array.from({length:4},(_,y)=>base+4*x+y))}
for(let slot=0;slot<=12;slot++){
    gv_buttons=buttons(10);
    gv_selected[0]=slot===0?0:9+slot;
    save();
    if(!valid() || encoded!==slot+1) throw Error("bad slot");
    gv_buttons=buttons(300);
    gv_selected[0]=777;
    restore();
    if(issue || gv_selected[0]!== (slot===0?0:299+slot)) throw Error("wrong new id");
}
for(encoded of [0,-1,14]){
    if(valid() || issue!=="UMS.Block")throw Error("corrupt index accepted");
    issue="";
}
encoded=2;
gv_buttons[0][0]=0;
restore();
if(issue!=="UMS.VerifyError")throw Error("missing restored owner");
issue="";
gv_selected[0]=999;
save();
if(issue!=="UMS.Block" || encoded!==2)throw Error("orphan stored as empty");
""")
print("PASS generated selection codec restores 12 new IDs and explicit absence, detects corrupt slots and missing controls")

inferred,details=generate(source,[],["gv_buttons[0][0]"],expanded=True)
assert "ControlAlias" in details and "gv_selected[i0]" in details,details
assert "UMS_SaveInt(k,gv_selected[i0])" not in inferred
assert "gv_selected[i0]=gv_buttons[slot0][slot1]" in inferred
assert "UMS_RegisterControl(k,gv_selected" not in inferred
unrelated=source+"\nint[4] gv_prices; int gv_cost; void Cost(){gv_cost=gv_prices[1];}"
other,details=generate(unrelated,[],["gv_buttons[0][0]"],expanded=True)
assert "UMS_SaveInt(k,gv_cost)" in other
assert "gv_cost=gv_prices[slot0]" not in other
print("PASS infer erased integer selections only from proven control arrays")
