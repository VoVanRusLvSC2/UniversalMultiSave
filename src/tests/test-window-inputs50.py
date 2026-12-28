"""Recover a literal argument environment without evaluating the caller."""
import re
import quickjs
from ums_scenario.fields import generate
from ums_scenario.presentation import binding_key
from ums_scenario.compiler.dialogs import project_families
source="""struct UI { int panel; int list; };
UI gv_ui;
void Make(int anchor,int w,int h);
void Make(int anchor,int w,int h) {
    DialogCreate(w,h,anchor,10,20,true);
    gv_ui.panel=DialogLastCreated();
    DialogSetImageVisible(gv_ui.panel,false);
    DialogControlCreate(gv_ui.panel,c_triggerControlTypeListBox);
    gv_ui.list=DialogControlLastCreated();
    DialogControlSetSize(gv_ui.list,PlayerGroupAll(),(w+40),h);
}
void Open(){ Make(c_anchorLeft,450,200); }
"""

panel = "gv_ui.panel"
calls = "Make(c_anchorLeft,450,200);"
assert panel in project_families(source+"void Again(){"+calls+"}")[0]
for invalid in (
    source.replace(calls,""),
    source.replace(calls,calls+"if(true){DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);}"),
    source.replace(calls,calls+"DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),false);"),
    source.replace(calls,"Make(c_anchorLeft,Next(),200);"),
    source+"void Again(){Make(c_anchorLeft,451,200);}",
    source.replace("DialogCreate(w", "w+=1; DialogCreate(w"),
    source.replace("gv_ui.panel=DialogLastCreated();", "Wait(0.0,c_timeGame);gv_ui.panel=DialogLastCreated();"),
    source.replace("DialogControlSetSize(", "Award(5); DialogControlSetSize("),
    source+"void Escape(){Register(Make);}",
    source+"int c_anchorLeft;",
):
    assert panel not in project_families(invalid)[0], invalid
# A cursor read before the helper cannot consume its output.
assert panel in project_families(source.replace(calls, "DialogLastCreated();"+calls))[0]
assert panel not in project_families(source, include_names={"Make"})[0]

adapter,report = generate(source,(panel,),("gv_ui.list",),expanded=True)
from ums_scenario.verification.builder_surfaces import verify_inputs
from ums_scenario.parser.lexer import tokens
assert "WindowInputs50\tDialog\tgv_ui.panel\tMake\tanchor=c_anchorLeft,w=450,h=200" in report
verify_inputs(list(tokens(adapter)),report.splitlines())
changed,_ = generate(source.replace("450","451"),(panel,),("gv_ui.list",),expanded=True)
def schema(code):
    return re.search(r'UMS_SaveString\("Bindings19","(\w+)"',code)[1]

assert schema(adapter) != schema(changed)
try:
    verify_inputs(list(tokens(changed)),report.splitlines())
except ValueError:
    pass
else:
    raise AssertionError("altered constructor inputs accepted")

name = "UMSX_UI"+binding_key(panel,"Dialog")
start = adapter.index("void "+name+"() {")
body = adapter[start:adapter.index("\n}",start)+2]
vm = quickjs.Context()
vm.eval("""
let gv_ui={}, serial=0, size, last, c_anchorLeft=7, c_triggerControlTypeListBox=4;
function DialogCreate(w,h,a,x,y,modal){
    if(w!==450 || h!==200 || x!==10 || y!==20 || !modal || a!==7) throw Error("layout");
    return ++serial;
}
function DialogLastCreated(){return serial;}
function DialogSetImageVisible(p,flag){if(p!==serial || flag)throw Error("background");}
function DialogControlCreate(parent,type){
    if(parent!==gv_ui.panel || type!==4)throw Error("owner");
    return ++serial;
}
function DialogControlLastCreated(){return serial;}
function PlayerGroupAll(){return "all";}
function DialogControlSetSize(child,pg,w,h) {
    if(child!==gv_ui.list || pg!=="all")throw Error("child");
    size=[w,h];
}
""")
vm.eval(re.sub(r"(?m)^    int ", "    let ", body.replace("void "+name,"function "+name)))
for _ in range(100):
    vm.eval("gv_ui={};size=null;"+name+"();")
    assert vm.eval("size[0]===490 && size[1]===200 && gv_ui.list===gv_ui.panel+1")
