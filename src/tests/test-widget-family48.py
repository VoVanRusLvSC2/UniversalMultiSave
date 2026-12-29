from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
import xml.etree.ElementTree as ET
source="""struct Hud {
    int[4] lv_box;
    int[4] lv_picture;
    int[4] lv_buy;
    int[4] lv_flag;
    int[4] lv_title;
};
Hud gv_hud;
void Attach(int p, int dx, int dy, string art) {
    DialogCreate(65,30,c_anchorCenter,dx,dy,true);
    gv_hud.lv_box[p]=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(gv_hud.lv_box[p],60,20,c_anchorCenter,0,0,StringToText("Name"),Color(100,100,100),false,0.0);
    gv_hud.lv_title[p]=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemImage(gv_hud.lv_box[p],30,15,c_anchorTopLeft,0,0,StringToText(""),art,c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_hud.lv_picture[p]=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemButton(gv_hud.lv_box[p],40,10,c_anchorCenter,0,0,StringToText("Tip"),StringToText("Buy"),"");
    gv_hud.lv_buy[p]=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemCheckBox(gv_hud.lv_box[p],45,15,c_anchorCenter,0,0,StringToText("Show"),false);
    gv_hud.lv_flag[p]=DialogControlLastCreated();
    GrantReward();
}
void Drop(int p) { DialogDestroy(gv_hud.lv_box[p]); }
"""
files={"hud":source}
state=scan_scripts(ET.fromstring("<TriggerData/>"),"",files)
code,report=generate("",[],[],expanded=True,scripts=state)

import sys
from pathlib import Path
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.templates import galaxy
from ums_scenario.parser.lexer import tokens, pairs
from widget_vm48 import widget_vm, install
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import widget_factories,verify,verify_claims

assert not index(code)["errors"]
assert len(state.widget_recipes)==5
assert "GrantReward" not in code
assert "UMSL48_Artwork(k)" in code and 'UMS_LoadInt(k+"surfx")' in code
factories=widget_factories(report.splitlines())
verify(code,factories=factories,startup=report.splitlines())
verify_claims(files.values(),factories)
for changed in ("libNtve_gf_CreateDialogItemCheckBox","libNtve_gf_CreateDialogItemButton","libNtve_gf_CreateDialogItemLabel"):
    try:
        verify(code.replace(changed,"libNtve_gf_CreateDialogItemImage"),factories=factories)
    except ValueError:
        continue
    raise AssertionError(changed)


def body(name):
    start=code.index("{",code.index("void "+name+"("))
    stream=list(tokens(code[start:]))
    return code[start:start+stream[pairs(stream)[0]].end]


vm=widget_vm(code)
hud=files["hud"]
install(vm,hud[:hud.index("struct Hud")]+hud[hud.index("void Attach"):])
install(vm,galaxy("ObservedWidget"))
install(vm,galaxy("WidgetArtwork48").replace("string UMSL48_Artwork", "void UMSL48_Artwork"))
install(vm,galaxy("WidgetOffsets48"))
install(vm,"void save() "+body("UMS_AutoSave"))
install(vm,"void restore() "+body("UMS_AutoPrepareFields"))
vm.eval("""
let c_maxPlayers=4, c_triggerControlTypeImage=7,libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
function UMSX_BankKeyExists(a,b,key){return bank.has(key.slice(1))}
function UMS_LoadString(k){return bank.get(k)}
for(let key of ["lv_title","lv_flag","lv_buy"])gv_hud[key]=[0,0,0,0];
let c_playerTypeUser=1,c_playerStatusActive=1;
function PlayerType(p){return p===2?1:0}
function PlayerStatus(p){return 1}
function DialogControlGetType(id){if(!pictures.has(id))throw Error("stale image");return c_triggerControlTypeImage}
let actual=[],geo=new Map(),assets=new Map(),saveDialog=DialogCreate,saveImage=libNtve_gf_CreateDialogItemImage;
DialogCreate=(w,h,a,x,y)=>{let id=saveDialog();geo.set(id,[x,y]);return id};
function libNtve_gf_CreateDialogItemButton(id){actual.push("button");return saveImage(id)}
function libNtve_gf_CreateDialogItemCheckBox(id){actual.push("checkbox");return saveImage(id)}
function libNtve_gf_CreateDialogItemLabel(id){actual.push("label");return saveImage(id)}
libNtve_gf_CreateDialogItemImage=(id,w,h,a,x,y,t,art)=>{
    actual.push("image");let handle=saveImage(id); assets.set(handle,art);table.set("UMS.ui."+handle+".2Image",art);return handle;
};
let previous=UMSL_Widget;
UMSL_Widget=(k,id,parent,control,writing)=>{
    previous(k,id,parent,control,writing);
    if(writing && !control){
        bank.set(k+"surfmode",1);
        bank.set(k+"surfx",geo.get(id)[0]);bank.set(k+"surfy",geo.get(id)[1]);
    }
    if(writing && control && assets.has(id)){
        bank.set(k+"u2Image",assets.get(id));bank.set(k+"u2HasImage",true);bank.set(k+"u2Type",8);
    }
};
for(let i=0;i<100;i++){
    bank.clear();
    Attach(2,-i,140,i%2?"icon.dds":"");
    save();
    if(i===0){
        let key="UMS.ui."+gv_hud.lv_picture[2]+".2Image";
        table.delete(key); save();
        let problem=errors.pop();
        if(!problem || problem[0]!=="UMS.Block" || !problem[1].endsWith(" P2"))throw Error("lost seat");
        table.set(key,"");bank.clear();save();
    }
    const artKey=[...bank.keys()].find(k=>k.endsWith("u2Image")).slice(0,-7);
    const geoKey=[...bank.keys()].find(k=>k.endsWith("surfx")).slice(0,-5);
    if(!UMSL48_HasOffsets(geoKey) || !UMSL48_HasArtwork(artKey))throw Error("missing capture");
    Drop(2);actual=[];
    restore();restore();
    if(grants!==i+1 || engine.size!==1 || pictures.size!==4) throw Error("double build or reward");
    if(actual.join(",")!=="label,image,button,checkbox") throw Error("wrong draw order "+actual);
    if(assets.get(gv_hud.lv_picture[2])!==(i%2?"icon.dds":""))throw Error("stale icon");
    if(geo.get(gv_hud.lv_box[2])[0]!==-i)throw Error("stale position");
    bank.delete(geoKey+"surfx");bank.delete(artKey+"u2Image");
    if(UMSL48_HasOffsets(geoKey)||UMSL48_HasArtwork(artKey))throw Error("missing input accepted");
    Drop(2);
}
if(errors.length)throw Error(JSON.stringify(errors[0]))
""")
print("PASS indexed dialog x100 with dynamic offsets, ordered labels, icons, buttons, checkboxes and no repeated rewards")

# Two active rows share the same factory. A missing lower image should
# only replace the two higher siblings in its own row.
vm.eval("""
bank.clear();
Attach(1,10,20,"one.dds"); Attach(2,30,40,"two.dds"); save();
const keys=["lv_title","lv_picture","lv_buy","lv_flag"];
const handles=p=>keys.map(k=>gv_hud[k][p]);
const row1=handles(1), row2=handles(2), rewards=grants;
// Simulate a previous load interrupted between child loops.
const dialogKey=[...bank.keys()].find(k=>k.endsWith("_1surfx")).slice(0,-5);
table.set("UMS49.repair."+dialogKey,true);
UMSL47_DialogControlDestroy(gv_hud.lv_picture[2]);
actual=[];
restore(); restore();
if(handles(1).join()!==row1.join() || handles(2)[0]!==row2[0])throw Error("unaffected sibling replaced");
if(actual.join()!=="image,button,checkbox")throw Error("lost stacking "+actual);
if([...table.keys()].some(k=>k.startsWith("UMS49.repair.")))throw Error("stale repair marker");
if(grants!==rewards || pictures.size!==8 || errors.length)throw Error("side effect during repair");
if([...pictures].filter(([id,parent])=>parent===gv_hud.lv_box[2]).map(([id])=>id).join()!==handles(2).join())
    throw Error("wrong draw order after partial loss");
Drop(1); Drop(2);
""")
print("PASS indexed partial repair preserves the other window and earlier siblings")

# The child was destroyed while the parent slot was rebound to a different
# valid dialog. A failed parent claim must not create controls in that window.
from ums_scenario.presentation import binding_key
host_key = binding_key("gv_hud.lv_box[i0]", "Dialog") + "_2"
vm.eval("""
bank.clear(); Attach(2,7,9,"icon.dds");save();
let foreign=DialogCreate(1,1,1,0,0);
Drop(2);actual=[];
gv_hud.lv_box[2]=foreign;
let originalClaim=UMSL47_Claim;
UMSL47_Claim=function(key,control,handle){
    if(key===""" + repr(host_key) + """)return foreign;
    return originalClaim(key,control,handle);
};
restore();
if(actual.length || pictures.size || !engine.has(foreign) || errors.length===0)
    throw Error("created a child on a foreign slot");
""")

from ums_scenario.analysis.widget_lifetime import helper_diagnostics
unnamed = source.replace("    gv_hud.lv_box[p]=DialogLastCreated();", """
    gv_hud.lv_box[p]=DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),30,10,c_anchorCenter,0,0,StringToText(""),StringToText(""),"");
""")
assert "UnboundDialogChild" in helper_diagnostics("hud", unnamed, index(unnamed))
assert not scan_scripts(ET.fromstring("<TriggerData/>"),"",{"hud":unnamed}).widget_recipes
print("PASS foreign owner rejected before child creation and anonymous UI reported")

# These failures leave a syntactically valid function and an otherwise
# complete register/claim/restore sequence. Only dataflow checks catch them.
from ums_scenario.verification.widget_factory import verify_indexed_families
stream = list(tokens(code))
expected = sum(row.startswith("IndexedWidget48\t") for row in report.splitlines())
assert expected > 0
assert verify_indexed_families(stream, pairs(stream), report.splitlines()) == expected
creator = "libNtve_gf_CreateDialogItemImage("
assert creator in code
wrapped = list(tokens(code.replace(creator, "UMSX_" + creator)))
assert verify_indexed_families(wrapped, pairs(wrapped), report.splitlines()) == expected
host_literal = '"' + binding_key("gv_hud.lv_box[i0]", "Dialog") + '"'
for old, new in (('"UMS49.repair."+' + host_literal, '"UMS49.repair."+"other"'),
                 ('DataTableSetBool(true,"UMS49.repair."', 'DataTableSetInt(true,"UMS49.repair."'),
                 (creator, "Custom_" + creator),
                 ("!UMSL48_HasOffsets(k)", "false"),
                 ("UMSL48_Artwork(k)", "OtherUMSL48_Artwork(k)"),
                 ("UMSL48_Artwork(k)", '"UMSL48_Artwork(k)"'),
                 ('UMS_LoadInt(k+"surfx")', 'UMS_LoadInt(k+"surfy")'),
                 ("UMSL48_Artwork(k)", '""'),
                 ("UMSL47_Owns(" + host_literal, "Wrong(" + host_literal)):
    assert old in code, old
    stream = list(tokens(code.replace(old, new)))
    try:
        verify_indexed_families(stream, pairs(stream), report.splitlines())
    except ValueError:
        continue
    raise AssertionError("Accepted damaged indexed fixture " + old)
print("PASS indexed factory rejects missing geometry, image source, preflight or ownership stamp")
