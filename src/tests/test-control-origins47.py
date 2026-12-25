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
from ums_scenario.templates import galaxy
def simulated(name):
    code = galaxy(name).replace("bool UMSF", "function UMSF")
    code = re.sub(r"^    int ", "    let ", code, flags=re.M)
    return re.sub(r"\b(int|string) ", "", code)
vm.eval(simulated("Selection48")+simulated("SelectionOwner48"))
vm.eval("""
let k="s",i0=0,p,mask,slot0,slot1,gv_buttons,gv_selected=[0],encoded=0,issue="";
const c_invalidDialogControlId=0;
const values=new Map(), IntToString=String;
function UMS_SaveInt(key,value){if(key==="sAlias")encoded=value;else values.set(key,value)}
function UMS_LoadInt(key){return key==="sAlias"?encoded:values.get(key)??0}
function DataTableSetString(_,id,text){issue=id}
function save(){"""+save+"""}
function valid(){"""+check+"""return true}
function restore(){"""+restore+"""}
function buttons(base){return Array.from({length:3},(_,x)=>Array.from({length:4},(_,y)=>base+4*x+y))}
for(let slot=0;slot<=12;slot++){
    values.clear();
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
// Aliases through distinct multidimensional cells must all rebind to one ID.
issue="";
gv_buttons=buttons(10);
gv_selected[0]=gv_buttons[0][1]=gv_buttons[2][2]=gv_buttons[2][3]=31;
save();
if(encoded!==3 || !valid() || values.get("sPeer2")!==11 || values.get("sPeer11")!==12)throw Error("lost peers");
gv_buttons=buttons(300);
gv_buttons[0][1]=gv_buttons[2][2]=gv_buttons[2][3]=888;
restore();
if(issue || gv_selected[0]!==888)throw Error("shared control");
gv_buttons[2][3]=999;
restore();
if(issue!=="UMS.VerifyError")throw Error("split owner accepted");
values.delete("sPeer12");
if(valid())throw Error("truncated peer chain accepted");
values.set("sPeer12",-1);
for(let next of [-2,0,1,2,13]){
    values.set("sPeer2",next);
    if(valid())throw Error("bad successor accepted");
}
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

# Exercise a real typed owner and the per-seat Type keys written by UMSX_Control.
from ums_scenario.presentation import binding_key
owned = """
int gv_host;
int[8] gv_click;
int gv_choice;
void Open(int i) {
    DialogCreate(i,100,c_anchorTop,0,0,false);
    gv_host=DialogLastCreated();
    DialogControlCreate(gv_host,c_triggerControlTypeButton);
    gv_click[i]=DialogControlLastCreated();
}
void Pick(int i) { gv_choice=gv_click[i]; }
"""
script,info = generate(owned, [], [], expanded=True)
assert "SelectionBinding48\tgv_choice\tgv_click[i0]\tgv_host" in info
assert not index(script)["errors"]
select = next(line for line in script.splitlines() if 'p=UMS_LoadInt(k+"Alias")' in line)
vm.eval("""
let gv_host=22, gv_click=[0,0,51], gv_choice=0, type=3, owner=22;
const c_maxPlayers=5;
function DialogControlGetDialog(id){return owner}
function DialogControlGetType(id){return type}
function rebind(){issue="";""" + select + """}
let prefix='""" + binding_key("gv_click[i0]", "Control") + """_2u';
encoded=4;
values.clear();
values.set("sPeer3",-1);
values.set(prefix+"2Type",4);
for(let i=0;i<100;i++){
    gv_click[2]++;
    rebind();
    if(issue || gv_choice!==gv_click[2]) throw Error("failed seat 2 choice");
}
owner=66; rebind();
if(issue!=="UMS.VerifyError")throw Error("wrong window");
owner=22; type=9; rebind();
if(issue!=="UMS.VerifyError")throw Error("wrong kind");
type=3; values.set(prefix+"3Type",5); rebind();
if(issue!=="UMS.VerifyError")throw Error("conflicting saved type");
values.clear(); rebind();
if(issue!=="UMS.VerifyError")throw Error("missing saved kind");
""")
print("PASS typed selection x100 with new IDs, owner, conflicting seats, missing and stale control kinds")

from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.selections import verify_selections


def inspect_selection(text):
    stream = list(tokens(text))
    return verify_selections(stream, pairs(stream), info.splitlines())


assert inspect_selection(script) == 1
for source_text, replacement in [
    ("gv_click[slot0],gv_host)", "gv_click[slot0],gv_other)"),
    ('k+"Peer"+IntToString(mask),-1', 'k+"Peer"+IntToString(mask),0'),
    ("UMSF48_CheckSelection(k,", "Wrong(k,"),
    ("UMSF48_Selected", "BrokenSelection"),
    ('IntToString(slot0)+"Raw48"', 'IntToString(0)+"Raw48"'),
    ("gv_choice=gv_click[slot0];", "gv_choice=gv_click[0];"),
]:
    try:
        inspect_selection(script.replace(source_text, replacement))
    except ValueError:
        continue
    raise AssertionError("Missed modified selection code " + source_text)
print("PASS packed selection capture, preflight, owner and replay mutation detection")
