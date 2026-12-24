"""Direct, nested and anonymous UI lifetimes must not contaminate one another."""
import quickjs

from ums_scenario.compiler.live_owners import resolve
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.templates import galaxy
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.parser.lexer import tokens, pairs

source = """
int gv_host;
int[8] gv_click;
void Build(int i) {
    DialogCreate(i,100,c_anchorTop,0,0,false);
    gv_host=DialogLastCreated();
    DialogControlCreate(gv_host,c_triggerControlTypeButton);
    gv_click[i]=DialogControlLastCreated();
}
"""
fields = {"gv_host":"Dialog", "gv_click[i0]":"Control"}
tree = index(source)
assert "gv_host" in tree["wholeRecords"]
assert resolve(tree,fields)=={"gv_click[i0]":"gv_host"}
code,report = generate(source,[],[],expanded=True)
assert "LiveOwnerCheck\tControl\tgv_click[i0]\tgv_host" in report
assert code.count("UMSF48_LiveOwner(k,gv_click[i0],gv_host,")==3
assert "int i0;" in code.split("bool UMS_AutoCheckFields(")[1].split("return false;")[0]


def audit(script):
    stream = list(tokens(script))
    return verify_live_owners(stream, pairs(stream), report.splitlines())


assert audit(code) == 1
for change in ["Other", "UMSF48_LiveOwner(k,gv_click[i0],wrong,true); UMSF48_LiveOwner"]:
    try:
        audit(code.replace("UMSF48_LiveOwner(k,", change + "(k,", 1))
    except ValueError:
        pass
    else:
        raise AssertionError("Accepted a damaged owner check")

scratch = """
void Scratch() {
    text caption;
    libNtve_gf_CreateDialogItemImage(gv_host,1,1,c_anchorCenter,0,0,StringToText(""),"a.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    caption=StringToText(libNtve_gf_DialogItemImage(DialogControlLastCreated(),0));
    DialogControlDestroy(DialogControlLastCreated());
}
"""
tree = index(source+scratch)
assert tree["widgets"]["all"] and not tree["widgets"]["unknownRetirement"]
assert resolve(tree, fields)
for replacement in ["Wait(1.0,c_timeGame);", "Opaque();", "gv_click[1]=DialogControlLastCreated();"]:
    changed=source+scratch.replace("    caption=",replacement+" caption=")
    assert not resolve(index(changed),fields)
for call in ["DialogControlDestroy(EventDialogControl())", "DialogDestroy(gv_host)",
             "DialogControlDestroyAll(gv_host)", "DialogDestroyAll()", "gv_click[i]=Other()"]:
    assert not resolve(index(source+"void Drop(int i){"+call+";}"), fields)
assert not resolve(index(source+scratch.replace("caption=StringToText(","caption=StringToText(1,")),fields)
record=source.replace("int gv_host;", "struct Panel { int host; }; Panel gv_ui;").replace("gv_host","gv_ui.host")
members={"gv_ui.host":"Dialog","gv_click[i0]":"Control"}
assert resolve(index(record),members)
assert not resolve(index(record+"void Replace(Panel src){ gv_ui=src; }"),members)

vm=quickjs.Context()
vm.eval("""
let error="", count=0;
function DataTableSetString(_,key,msg){error=key;}
function DialogControlGetDialog(id){count++; return 3;}
"""+galaxy("LiveOwner").replace("bool UMSF","function UMSF").replace("string key","key")
     .replace("int child","child").replace("int parent","parent").replace("bool beforeMutation","beforeMutation"))
assert vm.eval('UMSF48_LiveOwner("a",0,0,true) && count===0')
assert vm.eval('UMSF48_LiveOwner("a",4,3,true)')
assert vm.eval('!UMSF48_LiveOwner("a",4,5,true) && error==="UMS.Block"')
assert vm.eval('!UMSF48_LiveOwner("a",4,5,false) && error==="UMS.VerifyError"')
print("PASS typed dialog ownership, scratch retirement, indexed preflight and foreign owner rejection")
