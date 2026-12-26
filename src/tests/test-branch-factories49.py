"""Cross-check last-created control routing through all callers of a helper."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate

source = """
int gv_host;
int gv_other;
int[4] gv_a;
int[4] gv_b;
void Make(int parent,int slot,string choice){
    string selector;
    libNtve_gf_CreateDialogItemButton(parent,76,76,c_anchorTopLeft,1,1,StringToText(""),StringToText(""),"");
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),false);
    selector=choice;
    if(selector=="a"){gv_a[slot]=DialogControlLastCreated();}
    else if(selector=="b"){gv_b[slot]=DialogControlLastCreated();}
    else{}
}
void InitMap(){
    DialogCreate(400,200,c_anchorTop,0,0,false);
    gv_host=DialogLastCreated();
    Make(gv_host,1,"a");
    Make(gv_host,2,"b");
    DialogControlSetEnabled(gv_a[1],PlayerGroupAll(),false);
}
"""

def candidates(text):
    tree=index(text)
    assert not tree["errors"]
    return {r[0] for r in tree["widgets"]["branchFactories"]}

assert not candidates(source + source)
assert candidates(source)=={"gv_a[]","gv_b[]"}
assert not candidates(source.replace("gv_host,2","gv_other,2"))
assert not candidates(source.replace("string selector;", "string selector; parent=gv_other;"))
assert not candidates(source.replace('2,"b"', '2,"c"'))
assert candidates(source+"void Pass(){Unknown(gv_a[1]);}")=={"gv_b[]"}
code,report=generate(source,[],[],expanded=True)
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.registered_controls import verify

assert report.count("BranchOwner49\t")==2
assert report.count("BuilderControl49\t")==2
assert report.count("Partial\tControl\t")==2
assert not candidates(source.replace("selector=choice;", "Unknown();selector=choice;"))
def check(body):
    stream=list(tokens(body+source))
    verify(stream,pairs(stream),report.splitlines())

check(code)
try:
    verify(list(tokens(code)),{},report.replace("Make\t2","Make\t0").splitlines())
except ValueError:
    pass
else:
    raise AssertionError("Missing callers accepted")
site="UMSF49_Built(k,gv_a"
assert site in code
try:
    check(code.replace(site,"Missing(k,gv_a",1))
except ValueError:
    pass
else:
    raise AssertionError("Missing readback accepted")

# Field declaration order differs from both dispatch and construction order.
group = source[source.index("    libNtve"):source.index("\n}\nvoid InitMap")]
fixture = ("int[4] gv_c; int[4] gv_d; trigger ta; trigger tb;\n"
           +source[:source.index("\n}\nvoid InitMap")]+ "\n"
           +group.replace("gv_a","gv_c").replace("gv_b","gv_d")
           +"""
}
bool Left(bool test,bool run){int i; i=1; Make(gv_host,i,"a"); i+=1; Make(gv_host,i,"a"); return true;}
bool Right(bool test,bool run){int i; i=2; Make(gv_host,i,"b"); return true;}
void InitMap(){
    DialogCreate(400,200,c_anchorTop,0,0,false);
    gv_host=DialogLastCreated();
    ta=TriggerCreate("Left");
    tb=TriggerCreate("Right");
    TriggerExecute(tb,true,true);
    TriggerExecute(ta,true,true);
}
""")

def runs(text):
    return index(text)["widgets"]["branchRuns"]

assert runs(fixture)==[["Make",["gv_b[]","gv_d[]"],"Right",2,1],
                       ["Make",["gv_a[]","gv_c[]"],"Left",1,2]]
for old,new in (("i+=1","i+=2"),("i+=1","i+=0"),("i+=1","Unknown();i+=1"),
                ("tb,true,true","tb,true,false"),("i=1","i=Unknown()"),
                ("ta=true", "unused")):
    if old in fixture:
        assert not runs(fixture.replace(old,new))
assert not runs(fixture+"void Again(){TriggerExecute(tb,true,true);}")
ordered, manifest=generate(fixture,[],[],expanded=True)
assert manifest.count("BranchRun49\t")==2,manifest[-950:]

assert manifest.count("Ordered sibling suffix reconstruction.")==4

def audit_run(script):
    stream=list(tokens(script+fixture))
    verify(stream,pairs(stream),manifest.splitlines())

audit_run(ordered)
try:
    audit_run(ordered.replace("umsBranchRepair49=true;", "umsBranchRepair49=false;",1))
except ValueError:
    pass
else:
    raise AssertionError("Missing suffix repair accepted")

# Execute the emitted prepass itself. Deliberately keep an image alive
# above a missing button to force the suffix repair on every rollback.
import quickjs
from ums_scenario.presentation import binding_key
pos=ordered.index("    umsBranchRepair49=false;")
end=ordered.index("    }", ordered.index("        i0+=1;",ordered.index("    while (i0<3)",ordered.index("        i0+=1;",pos))))+5
ctx=quickjs.Context()
ctx.eval("""
let gv_a=[0,0,0],gv_b=[0,0,0],gv_c=[0,0,0],gv_d=[0,0,0],gv_host=8,c_triggerControlTypeButton=2,c_invalidDialogControlId=0;
let live=[], serial=0, keys=new Set();
function UMSF48_LiveOwner(k,id,p){return p===gv_host;}
function UMSF48_CheckRaw(k,id,p,t){return t===2;}
function UMS_LoadInt(k){return keys.has(k)?4:1;}
function UMS_RegisterControl(){}
function UMSL47_ForgetControl(){}
function DialogControlDestroy(id){live=live.filter(x=>x!==id);}
function UMSF48_PrepareRaw(k,id,p,t){if(id>0)throw Error("duplicate");live.push(++serial);return serial;}
function IntToString(i){return String(i);}
function prepare(){let k,i0,umsBranchRepair49;
"""+ordered[pos:end]+"""
}
""")
for path in ["gv_a","gv_b","gv_c","gv_d"]:
    for i in ([2] if path in ("gv_b","gv_d") else [1,2]):
        key=binding_key(path+"[i0]","Control")
        ctx.eval(f'keys.add("{key}_{i}Raw48");')
ctx.eval("""
function verifyOrder(){
    if(JSON.stringify(live)!==JSON.stringify([gv_b[2],gv_d[2],gv_a[1],gv_c[1],gv_a[2],gv_c[2]]))
        throw Error("wrong sibling order");
}
prepare();verifyOrder();
for(let i=0;i<100;i++){
    const first=gv_b[2];
    DialogControlDestroy(gv_a[1]);gv_a[1]=0;
    prepare();verifyOrder();
    if(gv_b[2]!==first)throw Error("unnecessary replacement");
    const previous=serial;
    prepare();verifyOrder();
    if(serial!==previous)throw Error("duplicate rebuild");
}
""")
