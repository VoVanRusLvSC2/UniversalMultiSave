"""An empty option reference can be compared or passed to a by-value helper."""
import quickjs
from ums_scenario.verification.empty_controls import verify
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.templates import galaxy
from ums_scenario.frontend.recovery_ast import index
from widget_vm48 import install
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
sample="""int gv_test;
void ReadOption(int id) {}
void Init(){gv_test=c_invalidDialogControlId; ReadOption(gv_test);
libNtve_gf_SetDialogItemChecked(gv_test,true,PlayerGroupAll());}
"""
def compile_source(text, files=None):
    state=scan_scripts(ET.fromstring("<TriggerData/>"),text,files or {})
    return generate(text,[],[],expanded=True,scripts=state)
code,report=compile_source(sample)

assert "EmptyControl50\tControl\tgv_test\t" in report
assert "DialogControlGet" not in "\n".join(l for l in code.splitlines() if "gv_test" in l)

def audit(body, evidence):
    stream=list(tokens(body))
    verify(stream,pairs(stream),evidence.splitlines())

audit(code,report)
for damaged in ("", report.replace("EmptyControl50","Missing"), report+report):
    try:
        audit(code,damaged)
    except ValueError:
        continue
    raise AssertionError("Missing or repeated evidence accepted")
for before,after in (
    ("UMSF50_EmptyControl(k,gv_test,0)", "true"),
    ("UMSF50_EmptyControl(k,gv_test,1)", "true"),
    ("UMSF50_EmptyControl(k,gv_test,2)", "true"),
    ("gv_test=UMSF50_EmptyValue(k)", "gv_test=0"),
    ("state!=1 && state!=2","false"),
):
    assert before in code
    try:
        audit(code.replace(before,after),report)
    except ValueError:
        continue
    raise AssertionError(before)

for bad in [
    sample.replace("int id", "fixed id"),
    sample.replace("ReadOption(int id) {}", "ReadOption(int id);"),
    sample.replace("ReadOption(int id) {}", "ReadOption(int id) {gv_test=DialogControlLastCreated();}"),
    sample+"void Reset(){gv_test=0;}",
    sample+"void Set(){gv_test+=1;}",
    sample+"void Shadow(){int gv_test;}",
    sample+"void Other(){Unknown(gv_test);}",
    sample.replace("int gv_test;", "int gv_test=17;"),
]:
    assert not index(bad)["widgets"]["sentinelReads"],bad
for text in ["void Other(){gv_test=3;}", "void ReadOption(int id) {}"]:
    assert "EmptyControl50" not in compile_source(sample,{"Local.galaxy":text})[1]

helper = "void gf_Layout(int k){gv_test=DialogControlLastCreated();}"
unused = sample + helper
assert "EmptyControl50" in compile_source(unused)[1]
for use in ["gf_Layout(2);", "Other(gf_Layout);", 'Other("gf_Layout");',
            "TriggerCreate(NextName());", "gv_test=1;"]:
    assert not index(unused+"void Use(){"+use+"}")["widgets"]["sentinelReads"], use
assert "EmptyControl50" not in compile_source(unused,{"L.galaxy":"void Use(){gf_Layout(1);}"})[1]
assert "EmptyControl50" not in compile_source(sample+helper.replace("int k",""))[1]

vm=quickjs.Context()
install(vm,galaxy("EmptyControl50"))
vm.eval("""
let bank={},errors={},c_invalidDialogControlId=-1;
function UMS_LoadInt(key){return bank[key]||0;}
function UMS_SaveInt(key,n){bank[key]=n;}
function DataTableSetString(_,key,msg){errors[key]=msg;}
for(let i=0;i<100;i++){
    let current=i%2===0 ? -1 : 0;
    if(!UMSF50_EmptyControl("k",current,0)) throw Error("capture");
    let id=-1-current;
    if(!UMSF50_EmptyControl("k",id,1)) throw Error("preflight");
    if(UMSF50_EmptyControl("k",id,2)) throw Error("missed mismatch");
    id=UMSF50_EmptyValue("k");
    if(id!==current || !UMSF50_EmptyControl("k",id,2)) throw Error("restore");
}
let old=bank.k;
if(UMSF50_EmptyControl("k",123,0) || bank.k!==old) throw Error("live handle");
for(let bad of [0,-1,3,200]){
    bank.k=bad;
    if(UMSF50_EmptyControl("k",-1,1)) throw Error("bad record");
}
""")
print("PASS empty UI value arguments, packed guards, 100 alternating restores and malformed records")
