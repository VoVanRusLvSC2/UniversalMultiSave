"""Exercise generated page references against changed IDs and malformed banks."""
import re
import quickjs

from ums_scenario.compiler.selections import compile_selections, dialog_pages
from ums_scenario.templates import galaxy
from ums_scenario.presentation import binding_key
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.selections import verify_selections

source = """
int[2][3] gv_pages;
int[9] gv_page;
void Select(int player,int a,int b){gv_page[player]=gv_pages[a][b];}
void InitGlobals(){gv_page[0]=c_invalidDialogId;}
"""
page = "gv_page[i0]"
owner = "gv_pages[i0][i1]"
rows = [(page,"Dialog",[("i0",9)]),(owner,"Dialog",[("i0",2),("i1",3)])]

def analyze(script, excluded=()):
    report = ["Partial\tDialog\t"+page+"\tExisting window"]
    return dialog_pages(script,rows,{owner},set(excluded),report)

assert not analyze(source, {"gv_pages"})
for write in ("gv_page[0]=DialogLastCreated();", "gv_page[0]=gv_pages[0];",
              "gv_page[1]=c_invalidDialogControlId;", "gv_page[1]+=1;",
              "int gv_page;", "int c_invalidDialogId;"):
    assert not analyze(source+"void Bad(){"+write+"}"),write
lines, report, checks = [], ["WindowSlots50\tDialog\t"+owner+"\t2,3"], []
plan = compile_selections({}, {}, lines, report, {}, analyze(source))[page]
key = 'k="'+binding_key(page,"Dialog")+'"+"_"+IntToString(i0);'
ownerkey = binding_key(owner,"Dialog")
capture = plan.transfer("Save",page,rows[0][2],key,checks,set())
restore = plan.transfer("Prepare",page,rows[0][2],key,checks,set())
script = "\n".join(lines + [
    "void UMS_AutoSave(){"+key+capture+"}",
    "bool UMS_AutoCheckFields(){"+' '.join(checks)+"return true;}",
    'void UMS_AutoPrepareFields(){k="'+ownerkey+'";'+key+restore+"}",
])

def verify(body):
    stream = list(tokens(body))
    assert verify_selections(stream,pairs(stream),report)==1

verify(script)
for pattern in ('+"Live"', '+"Empty50"', 'gv_page[i0]=gv_pages[slot0][slot1]'):
    assert pattern in script
    try:
        verify(script.replace(pattern,"bad"))
    except ValueError:
        continue
    raise AssertionError(pattern)

def convert(code):
    code = re.sub(r"\b(?:bool|void) (UMS\w+)\(",r"function \1(",code)
    code = re.sub(r"\b(?:int|string) (\w+)(?=[,)])",r"\1",code)
    code = re.sub(r"\bint ", "let ", code)
    return re.sub(r"p=p/(\d+);",r"p=Math.trunc(p/\1);",code)

vm=quickjs.Context()
vm.eval("""
let i0=0,slot0,slot1,k,p,mask,gv_page=[],gv_pages,bank=new Map(),error="";
const IntToString=String, libA55E0401_gv_ums_src=0, libA55E0401_gv_ums_sec=0;
function UMS_SaveInt(k,v){bank.set(k,v);}
function UMS_LoadInt(k){return bank.get(k)||0;}
function UMS_LoadBool(k){return !!bank.get(k);}
function UMSX_BankKeyExists(a,b,k){return bank.has(k.slice(1));}
function DataTableSetString(a,b,v){error=v;}
function assert(ok){if(!ok)throw new Error(error||"simulation failed");}
"""+convert(script))
vm.eval("""
function saveAll(){
    bank.clear();
    for(i0=0;i0<9;i0++) UMS_AutoSave();
}
function loadAll(){
    for(i0=0;i0<9;i0++) UMS_AutoPrepareFields();
}
const live="OWNER_1_2Live";
for(let n=0;n<100;n++){
    gv_pages=[[11,12,13],[14,15,16]];
    gv_page=[0,-1,16,16,0,16,0,-1,16];
    saveAll();
    assert(!error);
    assert(!UMS_AutoCheckFields());
    bank.set(live,true);
    error="";
    assert(UMS_AutoCheckFields());
    gv_pages=[[201,202,203],[204,205,206+n]];
    gv_page.fill(201);
    loadAll();
    assert(!error && gv_page[0]===0 && gv_page[1]===-1 && gv_page[2]===206+n);
    gv_page[2]=gv_pages[1][1];
    assert(gv_page[2]===205);
    loadAll();
    assert(gv_page[2]===206+n);
    bank.delete("PAGE_0Empty50");
    assert(!UMS_AutoCheckFields());
    error="";
}
""".replace("OWNER",ownerkey).replace("PAGE",binding_key(page,"Dialog")))
print("PASS page selection x100 with new handles, live slots, missing vacancy and repeated rollback")

# Apply the generated readback to a page array whose selected handle was
# exported as int. No UI setter is required to infer the source type.
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index

factory = """
int[2][3] gv_pages;
int[9] gv_page;
int[2][3] gv_art;
void Build(int i,int j){
    DialogCreate(1,1,c_anchorCenter,0,0,false);
    gv_pages[i][j]=DialogLastCreated();
    DialogControlCreate(gv_pages[i][j],c_triggerControlTypeImage);
    gv_art[i][j]=DialogControlLastCreated();
}
void Pick(int p){gv_page[p]=gv_pages[0][1];}
"""

def packed(code, report):
    stream = list(tokens(code))
    return verify_selections(stream, pairs(stream), report.splitlines())

code, details = generate(factory, [], [], expanded=True)
assert "Supported\tDialog\tgv_page[i0]\tPage reference" in details
assert "Partial\tDialog\tgv_pages[i0][i1]" in details
assert not index(code)["errors"]
assert packed(code, details) == 1
for bad, inventory in (
        (code, details.replace("PageUses50", "Lost")),
        (code, details.replace("DialogSelection50", "Lost")),
        (code, details.replace("SelectionReadback50", "Lost")),
        (code.replace("scanSlot<=6","scanSlot<6"), details),
        (code.replace('selectedItem!=UMS_LoadInt(savedKey+"Empty50")','selectedItem!=0'), details),
        (code.replace("if (!UMSF50_Selection","if (UMSF50_Selection"), details)):
    assert (bad, inventory) != (code, details)
    try:
        packed(bad, inventory)
    except ValueError:
        continue
    raise AssertionError("Invalid dialog selection accepted")
explicit = factory + "void Show(){DialogSetVisible(gv_page[1],PlayerGroupAll(),true);}"
assert "Supported\tDialog\tgv_page[i0]" in generate(explicit,[],[],expanded=True)[1]
for extra in ("Unknown(gv_page[2]);", "DialogDestroy(gv_page[1]);",
              "gv_page[0]=Other();", "DialogSetPositionRelative(gv_page[1],0,1,0,0,0);"):
    _, review = generate(explicit + "void Change(){"+extra+"}",[],[],expanded=True)
    assert "Supported\tDialog\tgv_page[i0]" not in review,extra

name = "UMSF50_Selection"+binding_key(page,"Dialog")
start = code.index("bool "+name)
helper = code[start:code.index("\n}",start)+2]
vm.eval(convert(helper).replace("string savedKey;", "let savedKey;"))
vm.eval("""
for(let n=0;n<100;n++){
    error="";
    gv_pages=[[11,12,16],[14,15,16]];
    gv_page=[0,-1,16,16,0,16,0,-1,16];
    saveAll();
    bank.set("OWNER_0_2Live",true);
    bank.set("OWNER_1_2Live",true);
    assert(UMS_AutoCheckFields());
    gv_pages=[[201,202,206+n],[204,205,206+n]];
    gv_page.fill(201);
    loadAll();
    assert(CHECK());
    gv_page[1]=0;
    assert(!CHECK());
    loadAll();
    gv_pages[1][0]=206+n;
    assert(!CHECK());
    gv_pages[1][0]=204;
    gv_pages[1][2]=777;
    assert(!CHECK());
    gv_pages[1][2]=206+n;
    bank.set("OWNER_1_2Live",false);
    assert(!CHECK());
    bank.set("OWNER_1_2Live",true);
    gv_page[2]=205;
    assert(!CHECK());
    loadAll();
    assert(CHECK());
}
""".replace("CHECK",name).replace("OWNER",ownerkey))
print("PASS page readback x100, inferred handles, duplicate peers, empty values and escaped uses")
