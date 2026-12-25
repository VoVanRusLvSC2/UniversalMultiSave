"""An explicitly owned cinematic image can outlive the worker that made it."""
import quickjs

from ums_scenario.fields import dialog_families, generate
from ums_scenario.templates import Lifecycle

source = """
struct Page { int lv_Picture; int lv_picture; };
Page gv_page;
void Build() {
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    gv_page.lv_Picture=DialogLastCreated();
    DialogSetVisible(gv_page.lv_Picture,PlayerGroupAll(),true);
    if (ShowSlide()) {
        Wait(2.0,c_timeGame);
        libNtve_gf_CreateDialogItemImage(gv_page.lv_Picture,480,240,c_anchorCenter,0,0,StringToText(""),"photo.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
        gv_page.lv_picture=DialogControlLastCreated();
        DialogControlSetFullDialog(gv_page.lv_picture,PlayerGroupAll(),true);
        DialogControlFadeTransparency(gv_page.lv_picture,PlayerGroupAll(),4.0,100.0);
        Award();
    }
}
"""
child="gv_page.lv_picture"
owner="gv_page.lv_Picture"
for bad in [
    source.replace("480,240,c_anchorCenter,0,0,String","Read(),240,c_anchorCenter,0,0,String"),
    source.replace("Image(gv_page.lv_Picture", "Image(DialogLastCreated()"),
    source.replace("int lv_picture","fixed lv_picture"),
    source+"void F(){Use(gv_page);}",
    source+"void F(){gv_page.lv_picture=DialogControlLastCreated();}",
    source+"void F(){int alias;alias=gv_page.lv_picture;}",
    source.replace("Award();","DialogDestroy(gv_page.lv_Picture);"),
    source.replace("gv_page.lv_picture=", "Wait(1,c_timeGame);gv_page.lv_picture="),
    source+"void Wait(fixed n,int clock){}",
]:
    assert child not in dialog_families(bad)[1],bad
assert child not in dialog_families(source,include_names={"gv_page"})[1]
windows,children,_=dialog_families(source)
assert children[child][0]==owner and child not in windows[owner]
code,report=generate(source,[],[],expanded=True,lifecycle=Lifecycle())
assert "ChildRebind" in report
create,load=[line.strip() for line in code.splitlines() if "UMSX_Child" in line]
assert "DialogControlSetFullDialog" in create
assert all(x not in create+load for x in ("Award(","ShowSlide(","Wait(","Fade"))
print("PASS conditional image keeps the case-sensitive parent and excludes decisions, waits and fades")

vm=quickjs.Context()
vm.eval("""
let k='img', c_invalidDialogControlId=-1, c_anchorCenter=4;
let gv_page={lv_Picture:1,lv_picture:0};
let id=10,owner=0,live=2,loaded=0,errors=0,dropped=0,full=0;
const StringToText=String,Color=()=>1,PlayerGroupAll=()=>1;
const c_triggerImageTypeNormal=1,c_triggerBlendModeNormal=0;
function UMS_LoadInt(key){return live;}
function libNtve_gf_CreateDialogItemImage(parent){owner=parent;return ++id;}
function DialogControlLastCreated(){return id;}
function DialogControlGetDialog(child){return owner;}
function DialogControlSetFullDialog(child,group,on){
    if(child!==id || !on)throw Error("wrong fullscreen target");
    full++;
}
function UMSX_Control(key,child,save){
    if(child!==id || save || owner!==gv_page.lv_Picture)throw Error("wrong child");
    loaded++;
}
function DataTableSetString(){errors++;}
function UMS_RegisterControl(){}
function UMSL47_ForgetControl(){}
function DialogControlDestroy(child){if(child!==id)throw Error("bad release");dropped++;}
"""+create.replace("void ","function ")+"function replay(){"+load+"}")
vm.eval("""for(let step=0;step<100;step++){
    gv_page.lv_Picture++;live=2;replay();replay();
    live=1;replay();replay();
}""")
assert vm.eval("loaded===200 && dropped===100 && id===110 && full===100 && !errors")
vm.eval("live=2;gv_page.lv_Picture=0;replay();")
assert vm.eval("errors===1 && id===110")
vm.eval("gv_page.lv_Picture=9;gv_page.lv_picture=6;replay();live=1;replay();")
assert vm.eval("errors===3 && loaded===200 && dropped===100 && gv_page.lv_picture===6")
print("PASS conditional image x100 restores fullscreen once and rejects absent or foreign parents")
