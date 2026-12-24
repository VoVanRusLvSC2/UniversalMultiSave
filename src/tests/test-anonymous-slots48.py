from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
import xml.etree.ElementTree as ET
import sys
from pathlib import Path
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.templates import galaxy
from ums_scenario.parser.lexer import tokens, pairs
from widget_vm48 import widget_vm, install
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import widget_factories,verify,verify_claims


button='libNtve_gf_CreateDialogItemButton(DialogLastCreated(),30,10,c_anchorCenter,0,0,StringToText(""),StringToText(""),"");'
source="""int[3] gv_window;
void Open(int i,bool show) {
    DialogCreate(1,1,c_anchorCenter,0,0,true);
    gv_window[i]=DialogLastCreated();
    if (show) { """+button+button+""" }
}
void Drop(int i) { DialogDestroy(gv_window[i]); }
"""


def scan(src):
    files={"hud":src}
    return scan_scripts(ET.fromstring("<TriggerData/>"),"",files), files["hud"]


state,hud=scan(source)
assert len(state.anonymous_widgets)==2, index(source)["widgets"].get("anonymousPlans")
code,report=generate("",[],[],expanded=True,scripts=state)
assert report.count("AnonymousWidget48\t")==2, report[:600]
assert not index(code)["errors"] and not index(hud)["errors"]
factories=widget_factories(report.splitlines())
verify(code,factories=factories,startup=report.splitlines())
verify_claims([hud],factories,report.splitlines())
for bad in ("=Wrong(", "[0]=UMSL47_RegisterControl("):
    broken=hud.replace("=UMSL47_RegisterControl(",bad,1)
    try:
        verify_claims([broken],factories,report.splitlines())
    except ValueError:
        continue
    raise AssertionError("incorrect source capture accepted")
assert len(scan(source.replace("if (show)", "if (i == 1)"))[0].anonymous_widgets)==2
for condition in ("i++ > 0","Opaque()","(i = 1) > 0"):
    assert not scan(source.replace("if (show)",f"if ({condition})"))[0].anonymous_widgets
assert not scan(source.replace("if (show)", "if (i++ > 0)"))[0].widget_recipes
assert len(scan(source.replace("Center,0,0","Center,-3,-4"))[0].anonymous_widgets)==2
assert not scan(source.replace("if (show)", "Wait(1.0,1);if (show)"))[0].anonymous_widgets
assert set(scan("// \U0001f600\n"+source)[0].anonymous_widgets)==set(state.anonymous_widgets)
def body(name):
    start=code.index("{",code.index("void "+name+"("))
    stream=list(tokens(code[start:]))
    return code[start:start+stream[pairs(stream)[0]].end]


vm=widget_vm(code)

install(vm,hud[:hud.index("int[3] gv_window")]+hud[hud.index("void Open"):])
install(vm,galaxy("ObservedWidget"))
install(vm,"void save() "+body("UMS_AutoSave"))
install(vm,"void restore() "+body("UMS_AutoPrepareFields"))
for name in state.anonymous_widgets:
    vm.eval("let "+name[:-2]+"=[0,0,0];")
vm.eval("""
let gv_window=[0,0,0], calls=0;
function libNtve_gf_CreateDialogItemButton(id){calls++;return libNtve_gf_CreateDialogItemImage(id)}
for(let i=0;i<100;i++){
    bank.clear(); calls=0;
    Open(1,i%2===0);
    save();
    Drop(1);
    Open(1,i%2!==0);
    restore();restore();
    if(engine.size!==1 || pictures.size!==(i%2===0?2:0) || calls!==2+pictures.size)
        throw Error("wrong controls "+[i,engine.size,pictures.size,calls]);
    Drop(1);
}
if(errors.length)throw Error(JSON.stringify(errors[0]))
""")
print("PASS anonymous button slots x100 with conditional creation and duplicate restore")

from ums_scenario.compiler.widget_factory import indexed_families
rows=[(key.replace("[]","[i0]"),kind,(3,)) for key,kind in state.observed_widgets.items()]
observed={path for path,_,_ in rows}
assert len(indexed_families(rows,observed,state,[]))==3
for missing in observed:
    diagnostics=[]
    assert not indexed_families(rows,observed-{missing},state,diagnostics)
    assert diagnostics[0].startswith("IncompleteWidget48")
assert not indexed_families(rows[:-1]+[(*rows[-1][:2],(4,))],observed,state,[])
print("PASS missing or mismatched anonymous slots exclude the whole reconstruction family")
