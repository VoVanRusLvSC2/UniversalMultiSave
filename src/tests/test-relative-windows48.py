"""Deferred placement of related include-owned windows, with fresh IDs."""
from pathlib import Path
from widget_vm48 import widget_vm, install
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index,verify_worker
import xml.etree.ElementTree as ET
src="""struct Menu { int lv_root; int lv_left; int lv_right; int lv_art; };
Menu gv_ui;
void Build() {
    DialogCreate(300,100,c_anchorCenter,0,0,true);
    gv_ui.lv_root=DialogLastCreated();
    DialogCreate(20,50,c_anchorBottom,0,0,true);
    DialogSetImageVisible(DialogLastCreated(),false);
    DialogSetPositionRelative(DialogLastCreated(),c_anchorTop,gv_ui.lv_root,c_anchorTopLeft,-5,6);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);
    gv_ui.lv_left=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),50,20,c_anchorTop,2,2,StringToText("Hello"),Color(100,100,100),false,2.0);
    gv_ui.lv_art=DialogControlLastCreated();
    DialogCreate(20,50,c_anchorBottom,0,0,true);
    DialogSetPositionRelative(DialogLastCreated(),c_anchorBottom,gv_ui.lv_root,c_anchorTopRight,4,0);
    gv_ui.lv_right=DialogLastCreated();
}
void Drop(){DialogDestroy(gv_ui.lv_right);DialogDestroy(gv_ui.lv_left);DialogDestroy(gv_ui.lv_root);}
"""
def prepare(s):
    return scan_scripts(ET.fromstring("<TriggerData/>"),"",{"menu":s})
state=prepare(src)
code,report=generate("",[],[],expanded=True,scripts=state)

verify_worker(code)
assert report.count("RelativeWindow48")==2
assert report.count("ScalarWidgetFactory")==4
assert "gv_ui.lv_root" in index(src)["widgets"]["unsafeScalar"]
assert "DialogSetPositionRelative(" not in code[code.index("void UMSX_Scalar"):]
# A self-link invalidates only its own disconnected component.
isolated=prepare(src.replace("gv_ui.lv_root,c_anchorTopLeft","gv_ui.lv_left,c_anchorTopLeft"))
assert "gv_ui.lv_left" not in isolated.scalar_widgets
assert "gv_ui.lv_right" in isolated.scalar_widgets
for bad in [
    src.replace("int lv_left;", "int[2] lv_left;").replace("gv_ui.lv_left","gv_ui.lv_left[1]"),
    src.replace("-5,6","Change(),6"),
    src.replace("-5,6","-5,6,7"),
    src.replace("gv_ui.lv_left=DialogLastCreated();","Wait(1.0,1); gv_ui.lv_left=DialogLastCreated();"),

    src+"void Escape(){Unknown(gv_ui.lv_root);}",
    src+"void Again(){gv_ui.lv_right=DialogLastCreated();}",
    src+"void DialogSetPositionRelative(){}",
    src.replace("gv_ui.lv_root=DialogLastCreated();",
                "DialogSetPositionRelative(DialogLastCreated(),c_anchorTop,gv_ui.lv_left,c_anchorTop,1,1); gv_ui.lv_root=DialogLastCreated();")
]:
    failed=prepare(bad)
    assert not any(row.startswith("RelativeWindow48") for row in failed.warnings), failed.warnings
    assert "gv_ui.lv_left[]" not in failed.scalar_widgets
print("PASS relative projections reject cycles, side effects, gaps, ambiguous writers, shadowing and escapes")

import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_scalar_widgets import scalar_widgets, verify_scalar_widgets
from ums_scenario.parser.lexer import tokens, pairs

def check(source):
    stream=list(tokens(source))
    rows=report.splitlines()
    verify_scalar_widgets(stream,pairs(stream),scalar_widgets(rows),rows)

check(code)
from ums_scenario.presentation import binding_key
from ums_scenario.verification.registered_controls import verify as verify_registered
from ums_scenario.templates import galaxy

def verify_hosts(text, rows):
    stream = list(tokens(text))
    verify_registered(stream, pairs(stream), rows.splitlines())

verify_hosts(code, report)
assert report.count("RelativeHost50") == 2
assert "Supported\tDialog\tgv_ui.lv_root\tRegistered window surface." in report
# A later explicit move can detach the dialog. The static edge is no
# longer an invariant for this family.
moved = prepare(src + "void Move(){DialogSetPosition(gv_ui.lv_left,c_anchorCenter,0,0);}")
assert not moved.relative_hosts
root = binding_key("gv_ui.lv_root", "Dialog")
left = binding_key("gv_ui.lv_left", "Dialog")
right = binding_key("gv_ui.lv_right", "Dialog")
call = f'UMSF50_RelativeHost(k,"{root}")'
for text, rows in (
    (code.replace(call, call.replace(root, right), 1), report),
    (code.replace(call, "true", 1), report),
    (code.replace('host+"surf"', 'child+"surf"', 1), report),
    (code, report.replace("RelativeHost50", "Removed", 1)),
):
    try:
        verify_hosts(text, rows)
    except ValueError as exc:
        assert "relative dialog" in str(exc)
    else:
        raise AssertionError("Damaged host guard accepted")
for old,new in (("UMSL47_LinkEnd(false);","UMSL47_LinkEnd(true);"),
                ("UMSL47_LinkBegin();",""),
                ("UMSL47_Widget(k,gv_ui.lv_left,false,true);","UMSL47_Widget(k,gv_ui.lv_right,false,true);"),
                ("UMSL47_Widget(k,gv_ui.lv_root,false,false);","")):
    try:
        check(code.replace(old,new))
    except ValueError as exc:
        assert "relative window" in str(exc)
    else:
        raise AssertionError("Corrupt relative link pass accepted")
print("PASS packed relative windows require both endpoint visits before link resolution")

files={"menu":src}
scan_scripts(ET.fromstring("<TriggerData/>"),"",files)
hud=files["menu"]
assert hud.count("DialogSetPositionRelative(")==2
vm=widget_vm(code)
install(vm,galaxy("RelativeHost50"))
vm.eval(f'const root="{root}",left="{left}",right="{right}";')
vm.eval("""
let gv_ui={},layout=new Map();
const c_anchorTop=1,c_anchorTopRight=2,c_anchorBottom=7,PlayerGroupAll=()=>1;
const libNtve_gf_CreateDialogItemLabel=libNtve_gf_CreateDialogItemImage;
function DialogSetImageVisible(){}
function DialogSetVisible(){}
function DialogSetPositionRelative(id,a,parent,ra,x,y){
 if(!engine.has(id)||!engine.has(parent))throw Error("stale placement");
 layout.set(id,{a,parent,ra,x,y});
}
function DialogGetRelativeDialog(id){return layout.get(id)?.parent||0}
function DialogGetRelativeAnchor(id){return layout.get(id).ra}
function DialogGetAnchor(id){return layout.get(id).a}
function DialogGetOffsetX(id){return layout.get(id).x}
function DialogGetOffsetY(id){return layout.get(id).y}
function DataTableSetString(_,k,v){if(k.startsWith("UMS."))errors.push([k,v]);else table.set(k,v)}
function DataTableGetString(_,k){return table.get(k)||""}
function UMS_LoadString(k){return bank.get(k)||""}
function UMSL_Widget(k,id,parent,control,save){
 if(!engine.has(parent)||(control&&pictures.get(id)!==parent))throw Error("stale payload");
 if(save)UMS_SaveBool(k+"UILive",true);
 if(control)return;
 k+="surf";
 if(save){
  UMS_SaveInt(k+"mode",layout.has(id)?3:1);
  if(layout.has(id))for(let prop of ["a","x","y"])UMS_SaveInt(k+prop,layout.get(id)[prop]);
 }
 UMSL47_LinkWindow(k,id,UMS_LoadInt(k+"mode"),save);
}
""")
install(vm,hud[:hud.index("struct Menu")]+hud[hud.index("void Build"):])
install(vm,Path("ums_scenario/galaxy/ObservedWidget.galaxy").read_text(encoding="utf-8-sig"))
install(vm,code[code.index("void UMSX_Scalar"):code.index("void UMSL47_ForgetControl")])
install(vm,code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
install(vm,code[code.index("void UMS_AutoPrepareFields"):code.index("void UMS_BindScenario")])
vm.eval("""
Build();
DialogSetPositionRelative(gv_ui.lv_left,2,gv_ui.lv_root,1,-33,0);
UMS_AutoSave();
function valid(){
 return UMSF50_RelativeHost(left,root) && UMSF50_RelativeHost(right,root);
}
if(!valid())throw Error("saved host "+JSON.stringify([...bank]));
const snapshot=new Map(bank);
for(const k of [root,left,right]){
 bank.set(k+"Slot47",1);
 bank.set(k+"UILive",false);
}
if(!valid())throw Error("empty family");
bank=snapshot;
for(let [k,v] of [[left+"surfparent",right+"surf"],[left+"surfparent",""],
                  [root+"Slot47",1],[root+"UILive",false],[root+"surfmode",3]]){
 let old=bank.get(k);
 bank.set(k,v);
 if(valid()||errors.pop()?.[0]!=="UMS.Block")throw Error("bad host accepted "+k);
 bank.set(k,old);
}
for(let i=0;i<100;i++){
 if(!valid())throw Error("host preflight");
 Drop();layout.clear();
 UMS_AutoPrepareFields();UMS_AutoPrepareFields();
 if(engine.size!==3||pictures.size!==1||pictures.get(gv_ui.lv_art)!==gv_ui.lv_left)throw Error("repeated constructor");
 const a=layout.get(gv_ui.lv_left),b=layout.get(gv_ui.lv_right);
 if(a.parent!==gv_ui.lv_root||b.parent!==gv_ui.lv_root||a.x!==-33||a.y!==0||a.a!==2||a.ra!==1||b.x!==4)throw Error("bad link");
 if(errors.length)throw Error(JSON.stringify(errors));
}
""")
print("PASS relative window family x100, fresh IDs and live offsets, no duplicate child")
