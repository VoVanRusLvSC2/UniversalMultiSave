"""Cross the zero-tick wait both ways and reject impossible parent records."""
import quickjs
from ums_scenario.compiler.ui_candidates import Candidate, Origin
from ums_scenario.templates import galaxy
from widget_vm48 import install

vm=quickjs.Context()
install(vm,galaxy("PrivateWindow49"))
vm.eval("""
const c_invalidDialogId=-1;
const bank=new Map();
const libA55E0401_gf_GuiGet=k=>bank.get(k)||"";
const UMS_LoadInt=k=>Number(bank.get("I"+k));
const UMS_LoadBool=k=>bank.get("B"+k)==="1";
let live=0,probes=0,valid=true;
const UMSF49_WindowRecord=k=>valid && k==="root";
function UMSF49_VerifyWindow(k,id){
 if(id<=0)throw Error("absent getter");
 probes++;return k==="root" && id===live;
}
let error="";
function DataTableSetString(_,k,v){error=k}
function record(flag,life,slot){
 bank.set("BrootLive",flag);
 bank.set("IrootLife",life);
 bank.set("IitemChild",slot);
 return UMSF49_PrivateRecord("root","item");
}
function expect(x){if(!x)throw Error("lifetime mismatch")}
for(let i=1;i<=100;i++){
 live=i+15;
 expect(record("1","2","1")&&UMSF49_PrivateWindow("root",live));
 expect(record("1","2","2")&&UMSF49_PrivateWindow("root",live));
 expect(!UMSF49_PrivateWindow("root",live+1));
 valid=false;expect(!record("1","2","2"));valid=true;
 expect(!record("0","1","2")&&error==="UMS.Block");
 expect(!record("","1","1")&&!record("1","02","1")&&!record("1","2",""));
 expect(record("0","1","1")&&UMSF49_PrivateWindow("root",-1));
 expect(!UMSF49_PrivateWindow("root",live)&&error==="UMS.VerifyError");
}
expect(probes===300);
for(let i=0;i<100;i++){
 for(const a of [1,2])for(const b of [1,2]){
    bank.set("IbackgroundChild",String(a));
    bank.set("IbuttonChild",String(b));
    expect(UMSF49_PrivateOrder("background","button")===(a===2||b===1));
 }
}
""")
print("PASS private window x100, deferred and present children, corruption and leaked windows")

from ums_scenario.compiler.dialogs import project_families
source="""int gv_ui; int gv_caption;
void InitGlobals(){gv_ui=c_invalidDialogId;gv_caption=c_invalidDialogControlId;}
void InitMap(){InitGlobals();}
void Show(){
DialogCreate(50,50,c_anchorCenter,0,0,false);
gv_ui=DialogLastCreated();
DialogSetImageVisible(gv_ui,false);
DialogControlCreate(gv_ui,c_triggerControlTypeLabel);
gv_caption=DialogControlLastCreated();
}
"""
def inventory(s):
    families={}
    project_families(s,closed_windows=families)
    return families

assert inventory(source)=={"gv_ui":["gv_caption"]}
for change in ('DialogSetTitle(gv_ui,StringToText(""));','DialogSetImage(gv_ui,"");'):
    assert inventory(source+"void Update(){"+change+"}")=={"gv_ui":["gv_caption"]},change
for change in ("DialogSetTitle(gv_ui);","Alien(gv_ui);","DialogDestroy(gv_ui);","gv_ui=0;"):
    assert not inventory(source+"void Update(){"+change+"}"),change
assert not inventory(source.replace("c_invalidDialogId","0"))
print("PASS private parent AST excludes foreign writes, invalid title setters, ID resets and destruction")

from types import SimpleNamespace
from ums_scenario.compiler.selector_arrays import bind_windows

evidence=[
    "Supported\tControl\ticon\tStock",
    "DialogLifetime\tDialog\tpanel\tPrivate constructor, 1 children, explicit absence",
    "StagedDefault49\tControl\ticon\tpanel",
    "StagedChild49\tControl\ticon\tpanel\tWorker\t2\t3\tDialogControlCreate",
    "BuilderControl49\tControl\ticon\tpanel\tc_triggerControlTypeImage\tChild\tconstructor",
]
def single(records,native="c_triggerControlTypeImage"):
    graph=SimpleNamespace(selectors={},private_windows={},built={"icon":(native,"panel","Child")})
    report=[Candidate(Origin.BUILDER, "panel", "Builder evidence"),*records]
    bind_windows({},graph,{"panel"},{"panel"},{},[("icon","Control",())],None,
                 report,[],{"panel":["icon"]})
    return graph.private_windows

assert single(evidence)=={"panel":("icon",)}
for i in range(4):
    assert not single(evidence[:i]+evidence[i+1:])
assert not single(evidence,"c_triggerControlTypeButton")
assert not single(evidence[:-1]+[evidence[-1].replace("constructor","DialogControlDestroy")])
print("PASS single staged image requires stock default, lifetime, supported child and no release")

record = source.replace("int gv_ui; int gv_caption;", """
struct Panel { int window; int caption; };
Panel gv_panel;
""").replace("gv_ui", "gv_panel.window").replace("gv_caption", "gv_panel.caption")
assert inventory(record) == {"gv_panel.window": ["gv_panel.caption"]}
for change in ("Alien(gv_panel);", "Alien(gv_panel.caption);", "Alien(gv_panel . caption);",
               "DialogDestroy(gv_panel.window);", "gv_panel.caption=0;", "Panel gv_panel;"):
    assert not inventory(record + "void Update(){" + change + "}"), change
print("PASS record window closure rejects escaped, shadowed and reassigned members")

nested = record.replace("Panel gv_panel;", "struct Root { Panel ui; }; Root gv_root;").replace(
    "gv_panel.", "gv_root.ui.")
assert inventory(nested) == {"gv_root.ui.window": ["gv_root.ui.caption"]}
for change in ("Alien(gv_root.ui);", "Alien(gv_root);", "Panel copy; copy=gv_root.ui;"):
    assert not inventory(nested + "void Update(){" + change + "}"), change
