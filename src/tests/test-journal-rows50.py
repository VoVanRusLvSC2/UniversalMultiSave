"""Indexed stock controls read saved content without replaying unrelated work."""
import sys
from pathlib import Path
from xml.etree import ElementTree

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key
from ums_scenario.templates import galaxy
from widget_vm48 import widget_vm, install

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_scalar_widgets import scalar_widgets, verify_widget_preflight

source = """
const int count=3;
struct Row { string icon; string title; };
Row[4] catalog;
int gv_host;
int[4] gv_picturesA;
int[4] gv_labelsA;
int[4] gv_otherPanels;
int[4] gv_otherCells;
void Build(){
    int j;
    const int top=count;
    const int step=1;
    DialogCreate(400,200,c_anchorCenter,0,0,true);
    gv_host=DialogLastCreated();
    DialogSetImageVisible(gv_host,false);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    j=1;
    for(;(step>=0 && j<=top)||(step<0 && j>=top);j+=step){
        libNtve_gf_CreateDialogItemImage(gv_host,60,60,c_anchorCenter,0,0,StringToText(""),catalog[j].icon,c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
        gv_picturesA[j]=DialogControlLastCreated();
        DialogControlFadeTransparency(gv_picturesA[j],PlayerGroupAll(),0.0,100.0);
        libNtve_gf_CreateDialogItemImage(gv_otherPanels[j],60,60,c_anchorCenter,0,0,StringToText(""),catalog[j].icon,c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
        gv_otherCells[j]=DialogControlLastCreated();
        libNtve_gf_CreateDialogItemLabel(gv_host,60,60,c_anchorCenter,0,0,StringToText(catalog[j].title),Color(100,100,100),false,2.0);
        gv_labelsA[j]=DialogControlLastCreated();
    }
}
void Drop(){DialogDestroy(gv_host);}
"""


def build(src, drop_claim=False):
    files = {Path("selection.galaxy"):src}
    state = scan_scripts(ElementTree.fromstring("<TriggerData/>"),"",files)
    if drop_claim:
        state.direct_claims.remove("gv_labelsA[]")
    return (*generate("",[],[],expanded=True,scripts=state,index_controls=True), next(iter(files.values())))


code, report, hud = build(source)
assert report.count("LoopPayload50")==2, report
incomplete, audit, _ = build(source, drop_claim=True)
assert "LoopPayload50" not in audit and "UMSL48_Caption(" not in incomplete
rows = report.splitlines()
fields = scalar_widgets(rows)


def verify(script):
    stream = list(tokens(script))
    return verify_widget_preflight(stream,pairs(stream),rows,fields)


assert verify(code)==3
from check_scalar_widgets import migrated_claims
previous = ["DirectClaim48\tDialog\tgv_host\toriginal"]
assert len(migrated_claims(previous,rows,fields))==1
for broken in ([], [r for r in rows if not r.startswith("WidgetPreflight\tDialog")]):
    try:
        migrated_claims(previous, broken, fields)
    except ValueError:
        continue
    raise AssertionError("Missing owner preflight accepted")
for old,new in (("UMSL48_HasArtwork(k)", "true"), ("UMSL48_CheckContent(k,gv_labelsA[i0],true)", "Ignored()"),
                ("UMSL48_Caption(\"","UMSL48_Caption(\"wrong"), ("i0<4;", "i0<3;")):
    assert old in code
    try:
        verify(code.replace(old,new))
    except ValueError:
        continue
    raise AssertionError(old)

for old,new in (("step=1","step=2"),("count=3","count=4"),("j<=top","j<top"),
                ("catalog[j].title","Grant()"),("j+=step","j+=1"),
                ("gv_labelsA[j]=", "Award();gv_labelsA[j]="), ("catalog[j].icon","catalog[j+1].icon")):
    assert "LoopPayload50" not in build(source.replace(old,new))[1], old

factory=code[code.index("void UMSX_Scalar"):code.index("void UMSL47_ForgetControl")]
assert all(name not in factory for name in ("catalog", "gv_otherPanels", "gv_otherCells", "FadeTransparency"))
vm=widget_vm(code)
vm.eval("""
let gv_host=0,gv_picturesA=Array(4).fill(0),gv_labelsA=Array(4).fill(0),order=[];
const c_maxPlayers=3,c_triggerControlTypeImage=2,c_triggerControlTypeLabel=3;
const libA55E0401_gv_ums_src=1,libA55E0401_gv_ums_sec=2;
const UMSX_BankKeyExists=(a,b,k)=>bank.has(k),UMS_LoadString=k=>bank.get("S"+k),UMS_LoadText=k=>bank.get("NameT"+k);
function DialogSetImageVisible(){}
function DialogSetVisible(){}
function PlayerGroupAll(){return 1}
const createPicture=libNtve_gf_CreateDialogItemImage;
libNtve_gf_CreateDialogItemImage=function(parent,w,h,a,x,y,t,icon){order.push(icon);return createPicture(parent)};
function libNtve_gf_CreateDialogItemLabel(parent,w,h,a,x,y,caption){order.push(caption);return createPicture(parent)}
""")
for module in ("WidgetContent48","WidgetArtwork48"):
    helper=galaxy(module)
    helper=helper[helper.index("bool UMSL48_Has"):].split("color UMSL48_Tint")[0]
    install(vm,helper.replace("text UMSL48_Caption","string UMSL48_Caption"))
install(vm,hud[:hud.index("const int count=")])
install(vm,galaxy("ObservedWidget"))
install(vm,factory.replace("int i0;", "let i0;"))
for i in range(1,4):
    for name,value in (("gv_picturesA","icon"+str(i)),("gv_labelsA","" if i==2 else "row"+str(i))):
        k=binding_key(name+"[i0]","Control")+"_"+str(i)+"u2"
        if name=="gv_picturesA":
            vm.eval(f'bank.set("{k}Type",3);bank.set("{k}HasImage",true);bank.set("S{k}Image","{value}");')
        else:
            vm.eval(f'bank.set("{k}Type",4);bank.set("{k}Prop",16);bank.set("NameT{k}Prop16","{value}");')
vm.eval("UMSX_Scalar"+binding_key("gv_host","Dialog")+"();")
assert vm.eval("order.join()")=="icon1,row1,icon2,,icon3,row3"
install(vm,code[code.index("void UMS_AutoPrepareFields"):code.index("void UMS_BindScenario")])
for path,kind in (("gv_host","Dialog"),("gv_labelsA[i0]","Control"),("gv_picturesA[i0]","Control")):
    for suffix in ([""] if kind=="Dialog" else ["_0","_1","_2","_3"]):
        k=binding_key(path,kind)+suffix
        vm.eval(f'bank.set("{k}Slot47",{1 if suffix=="_0" else 2});bank.set("{k}UILive",{str(suffix!="_0").lower()});')
vm.eval("""
let gv_otherCells=Array(4).fill(0);
for(let cycle=0;cycle<100;cycle++){
    order=[];
    if(cycle%2===0) UMSL47_DialogDestroy(gv_host);
    else UMSL47_DialogControlDestroy(gv_picturesA[2]);
    UMS_AutoPrepareFields();
    UMS_AutoPrepareFields();
    if(order.join()!==(cycle%2===0?"icon1,row1,icon2,,icon3,row3":"icon2"))throw Error(order.join());
    if(pictures.size!==6||engine.size!==1||errors.length)throw Error(JSON.stringify(errors));
}
""")
for name,probe,key in (("gv_picturesA","Artwork","S{}u2Image"),("gv_labelsA","Caption","NameT{}u2Prop16")):
    slot=binding_key(name+"[i0]","Control")+"_2"
    assert vm.eval(f'UMSL48_Has{probe}("{slot}")')
    vm.eval(f'bank.delete("{key.format(slot)}")')
    assert not vm.eval(f'UMSL48_Has{probe}("{slot}")')
print("PASS journal rows restore saved captions and images in creation order and reject missing payloads")
