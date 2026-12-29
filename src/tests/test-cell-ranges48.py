from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.compiler.cell_ranges import selector
source="""int gv_frame;
int[5] gv_items;
void Init(){
    int i;
    const int last=3;
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    gv_frame=DialogLastCreated();
    i=0;
    for(;i<=last;i+=1){
        DialogControlCreate(gv_frame,c_triggerControlTypeButton);
        gv_items[i]=DialogControlLastCreated();
    }
    DialogControlCreate(gv_frame,c_triggerControlTypeProgressBar);
    gv_items[4]=DialogControlLastCreated();
    libNtve_gf_SetDialogItemCurrentValue(gv_items[4],12.0,PlayerGroupAll());
}
"""
code,report=generate(source,[],[],expanded=True)
from widget_vm48 import install
from ums_scenario.templates import galaxy
from ums_scenario.frontend.recovery_ast import verify_worker
import quickjs

def audit(text):
    stream=list(tokens(text))
    assert verify_live_owners(stream,pairs(stream),report.splitlines())==1

assert report.count("CellRange48")==2 and "ProjectedChild48" in report
verify_worker(code)
audit(code)
try:
    audit(code.replace("slot<=3","slot<=4"))
except ValueError:
    pass
else:
    raise AssertionError("altered type boundary")
for bad in (source.replace("last=3","last=4"), source.replace("last=3","last=2"),
            source.replace("const int","int"), source.replace("i+=1","i+=2"),
            source.replace("gv_items[i]=", "i+=1;gv_items[i]="),
            source.replace("12.0","Opaque()"),source.replace("int[5]","int[6]")):
    _,rows=generate(bad,[],[],expanded=True)
    assert "CellRange48" not in rows, bad

vm=quickjs.Context()
fn=selector("gv_items[i0]")
start=code.index("int "+fn+"(")
recipe = code[start:code.index("\n}",start)+2]
# Even one exact selector in the output is insufficient if a second,
# conflicting body can bind the same name.
try:
    audit(code + "\n" + recipe.replace("slot<=3", "slot<=4"))
except ValueError as exc:
    assert "Changed cell selector" in str(exc), exc
else:
    raise AssertionError("ambiguous selector with a changed boundary")
install(vm,recipe)
install(vm,galaxy("LiveControl48"))
vm.eval("""
let c_triggerControlTypeButton=1,c_triggerControlTypeProgressBar=9,c_invalidDialogControlId=0;
let saved={},ids={},seq=0,errors=[];
function UMS_SaveInt(k,v){saved[k]=v}
function UMS_LoadInt(k){return saved[k]||0}
function DialogControlGetType(id){return ids[id]}
function DialogControlGetDialog(id){return 44}
function UMSX_DialogControlCreate(owner,kind){ids[++seq]=kind;return seq}
function UMS_RegisterControl(){}
function DataTableSetString(_,k,v){errors.push(v)}
for(let n=0;n<100;n++){
    for(let i=0;i<5;i++){
        let kind=SELECT(i),key="slot"+i;
        if(kind!==(i===4?9:1))throw Error("kind");
        let initial=UMSX_DialogControlCreate(44,kind);
        if(!UMSF48_SaveRaw(key,initial,44,kind))throw Error("capture");
        delete ids[initial];
        if(!UMSF48_CheckRaw(key,0,44,kind,true,""))throw Error("check");
        let id=UMSF48_PrepareRaw(key,0,44,kind);
        if(id===initial||ids[id]!==kind||UMSF48_PrepareRaw(key,id,44,kind)!==id)throw Error("duplicate");
    }
}
if(errors.length||SELECT(5)!==-1||SELECT(-1)!==-1)throw Error("limits");
saved.slot4Raw48=saved.slot3Raw48;
if(UMSF48_CheckRaw("slot4",0,44,9,true,""))throw Error("wrong kind");
""".replace("SELECT",fn))
print("PASS mixed control arrays x100, typed rebind, duplicate prevention, altered selector and uncertain ranges")

# Reading another array at i+1 cannot invalidate the native kind selector.
other = source.replace("int gv_frame;", "int gv_frame; int[8] gv_peer;").replace(
    "gv_items[i]=DialogControlLastCreated();", "gv_items[i]=DialogControlLastCreated();gv_peer[(i+1)]=0;")
from ums_scenario.frontend.recovery_ast import index

def ranges(text):
    facts=index(text)["widgets"]
    return [(lo,hi) for site,lo,hi in facts["cellRanges"] if facts["widgetOwners"][site][0]=="gv_items[]"]

assert (0,3) in ranges(other)
for index_expr in ("Other(i)","i+Next()","i+last"):
    assert (0,3) not in ranges(other.replace("i+1",index_expr))
print("PASS shifted companion slots preserve literal bounds without accepting mutations or calls")
