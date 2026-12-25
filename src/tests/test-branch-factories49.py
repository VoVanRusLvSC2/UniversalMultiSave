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
