"""An anonymous decoration may follow publication before an independent loop."""
from ums_scenario.compiler.dialogs import project_families
from ums_scenario.compiler.displaced import Handoffs
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import verify_worker

source = """
struct Menu {int lv_cover; int[8] lv_pages;};
Menu gv_menu;
int gv_count;
void InitGlobals(){gv_menu.lv_cover=c_invalidDialogId;}
bool Make(bool check, bool run) {
    int i;
    if(!run){return true;}
    DialogCreate(300,100,c_anchorTop,0,30,true);
    gv_menu.lv_cover=DialogLastCreated();
    DialogSetImageVisible(DialogLastCreated(),false);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),450,130,c_anchorTop,0,-30,StringToText(""),"cover.dds",c_triggerImageTypeEndCap,false,Color(100,100,100),c_triggerBlendModeNormal);
    i=1;
    for(;i<=gv_count;i+=1){
        DialogCreate(700,500,c_anchorTop,0,80,true);
        gv_menu.lv_pages[i]=DialogLastCreated();
        libNtve_gf_CreateDialogItemImage(DialogLastCreated(),620,330,c_anchorTop,0,40,StringToText(""),"page.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    }
    return true;
}
void InitMap(){InitGlobals();}
"""
field = "gv_menu.lv_cover"
builders, _, private = project_families(source)
assert private[field] == []
body = builders[field]
assert "page.dds" not in body and "gv_count" not in body
assert body.index("cover.dds") < body.index(field)
code, report = generate(source, [], [], expanded=True, handoffs=Handoffs(source))
verify_worker(code)
assert "Supported\tDialog\t"+field+"\tPrivate artwork window." in report, report[:500]

for bad in (
    source.replace("i=1;", "Escape(DialogControlLastCreated()); i=1;"),
    source.replace("i<=gv_count", "i<=Read(DialogLastCreated())"),
    source.replace("DialogCreate(700", "Use(DialogControlLastCreated()); DialogCreate(700"),
    source.replace("gv_menu.lv_pages[i]", "gv_menu.lv_pages[Read(DialogControlLastCreated())]"),
    source.replace('"page.dds"', "Read(DialogControlLastCreated())"),
    source.replace('"cover.dds"', "Read(gv_count)"),
    source.replace("    return true;", "    Escape(DialogLastCreated()); return true;"),
    source.replace("    i=1;", "    Wait(0.1,c_timeGame); i=1;"),
    source + "void Borrow(){Escape(gv_menu);}",
    source + "void Destroy(){DialogDestroyAll();}",
):
    assert field not in project_families(bad)[2], bad

# Run the generated recovery code. A failed child must leave the previous
# binding intact and retire only the new, incomplete window.
import quickjs
from widget_vm48 import install

start = code.index("void UMSX_UI")
factory = code[start:code.index("\n}", start)+2]
name = factory.split("(")[0].split()[1]
vm = quickjs.Context()
install(vm, factory)
vm.eval("""
let gv_menu={lv_cover:-1}, seq=0, fail=false, freed=[], errors=0;
const c_anchorTop=0,c_triggerImageTypeEndCap=1,c_triggerBlendModeNormal=0;
function DialogCreate(){return ++seq}
function DialogLastCreated(){return seq}
function DialogSetImageVisible(id,v){if(id!==seq||v)throw Error('wrong background')}
function StringToText(v){return v}
function Color(){return 0}
function libNtve_gf_CreateDialogItemImage(id,w,h,a,x,y,t,file){
    if(file!=='cover.dds'||id!==seq||gv_menu.lv_cover===seq)throw Error('early publication');
    return fail?0:1;
}
function UMSX_DialogDestroy(id){freed.push(id)}
function DataTableSetString(_,k,msg){if(k!=='UMS.VerifyError')throw Error(msg);errors++}
for(let n=0;n<100;n++){
    const old=gv_menu.lv_cover;
    fail=true;
    """+name+"""();
    if(old!==gv_menu.lv_cover||freed[n]!==seq||errors!==n+1)throw Error('failed recovery');
    fail=false;
    """+name+"""();
    if(gv_menu.lv_cover!==seq||freed.length!==n+1)throw Error('missing publication');
}
""")

# Destroying another named dialog also runs the isolation analysis. The
# stronger private builder must retain its ordered history in that case.
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners

mixed = source + "int gv_other;void Release(){DialogDestroy(gv_other);}"
state = scan_scripts(ET.fromstring("<TriggerData/>"), mixed, {})
assert state.widgets[field] == "Dialog"
handoffs = Handoffs(mixed)
code, report = generate(mixed, [], [], expanded=True, scripts=state, handoffs=handoffs)
code = handoffs.apply()+"\n"+code
assert "Supported\tDialog\t"+field+"\tPrivate artwork window." in report
assert "ArtHistory49\tDialog\t"+field in report
stream = list(tokens(code))
verify_live_owners(stream, pairs(stream), report.splitlines())
