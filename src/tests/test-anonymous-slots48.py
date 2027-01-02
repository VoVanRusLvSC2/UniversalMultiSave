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
for original,wrong in (
    ("UMSF49_SaveEmptyWindow(k,gv_window[i0])","UMSF49_SaveEmptyWindow(k,gv_window[0])"),
    ("gv_window[i0]=UMSF49_EmptyWindow(k)","gv_window[0]=UMSF49_EmptyWindow(k)"),
):
    assert original in code
    try:
        verify(code.replace(original,wrong),factories=factories,startup=report.splitlines())
    except ValueError as error:
        assert "empty window binding" in str(error), error
    else:
        raise AssertionError("Wrong slot accepted")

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

from ums_scenario.native import core

def indexed_families(rows, observed, state, report):
    return core.indexed_families(rows, observed, state, report)[0]

rows=[(key.replace("[]","[i0]"),kind,(3,)) for key,kind in state.observed_widgets.items()]
observed={path for path,_,_ in rows}
assert len(indexed_families(rows,observed,state,[]))==3
for missing in observed:
    diagnostics=[]
    assert not indexed_families(rows,observed-{missing},state,diagnostics)
    assert diagnostics[0].startswith("IncompleteWidget48")
assert not indexed_families(rows[:-1]+[(*rows[-1][:2],(4,))],observed,state,[])
print("PASS missing or mismatched anonymous slots exclude the whole reconstruction family")

image='libNtve_gf_CreateDialogItemImage(DialogLastCreated(),30,15,c_anchorTopLeft,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);'
fade='DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),20.0,1.0);'
fixture=source.replace(button+button,(image+fade+image)*6+button)
state,hud=scan(fixture)
assert list(state.private_images.values()) == ["fade", "fixed"]*6
code,report=generate("",[],[],expanded=True,scripts=state)
assert report.count('IndexedImageCheck49') == 12
assert report.count('RegisteredControl49') == 12, report[:900]
assert report.count('Supported\tControl\tgv_umsAnon48_') == 12
assert report.count('Partial\tControl\tgv_umsAnon48_') == 1
for check in ('UMSX_CheckStartupImage47(k,','UMSL48_CheckArtwork(k,','!UMSL48_HasArtwork(k)'):
    assert code.count(check) == 12, check
assert not index(code)["errors"] and not index(hud)["errors"]
for body in (image, image+fade.replace("20.0","i")+button,
             image+button.replace("30","DialogControlLastCreated()"),
             image.replace('"frame.dds"', 'StringWord("abc",i)')+button):
    assert not scan(source.replace(button+button,body))[0].private_images
print("PASS indexed image capture, preflight and readback for 12 sites with ambiguous uses rejected")

factories = widget_factories(report.splitlines())
verify(code, factories=factories, startup=report.splitlines())
for call in ("UMSX_CheckStartupImage47(k,", "UMSL48_CheckArtwork(k,", "UMSL48_HasArtwork(k)"):
    try:
        verify(code.replace(call, "Bad"+call, 1), factories=factories, startup=report.splitlines())
    except ValueError as error:
        assert "indexed image" in str(error), error
    else:
        raise AssertionError(call)
print("PASS packed image verification rejects missing capture, preflight or readback")

priority="libNtve_gf_SetDialogItemRenderPriority(DialogControlLastCreated(),400,PlayerGroupAll());"
label='libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),30,15,c_anchorCenter,0,0,StringToText(""),Color(100,100,100),false,1.0);'
style='libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Title",PlayerGroupAll());'
for constructor, setter in ((image,priority),(label,style)):
    for action, expected in ((setter,1),(setter.replace("PlayerGroupAll()", "PlayerGroupSingle(1)"),0)):
        state,hud=scan(source.replace(button+button,constructor+action+button))
        code,report=generate("",[],[],expanded=True,scripts=state)
        assert report.count("RegisteredControl49") == expected, report[:900]
        assert not index(code)["errors"]
print("PASS anonymous defaults require a typed setter and all-seat audience")

# Every fallthrough must replace the cursor, including the missing else.
for tail,expected in (
    ("if(show){"+button+"}else{"+button+"}",1),
    ("if(show){"+button+"}"+button,1),
    ("if(show){"+button+"}",0),
    ("if(show){"+button+"}else{"+priority+button+"}",0),
):
    state,_=scan(source.replace(button+button,label+style+tail))
    _,report=generate("",[],[],expanded=True,scripts=state)
    assert report.count("RegisteredControl49")==expected, (tail,report[:500])
print("PASS branch joins require cursor replacement on all paths")

tint="libNtve_gf_SetDialogItemDesaturationColor(DialogControlLastCreated(),Color(0,20,30),PlayerGroupAll());"
gray="libNtve_gf_SetDialogItemDesaturated(DialogControlLastCreated(),true,PlayerGroupAll());"
for setters,expected in ((gray+tint,1),(gray+tint.replace("PlayerGroupAll()", "PlayerGroupSingle(1)"),0)):
    state,_=scan(source.replace(button+button,image+setters+button))
    _,report=generate("",[],[],expanded=True,scripts=state)
    assert report.count("RegisteredControl49")==expected, report[:500]
print("PASS desaturation tint requires every player baseline")

# Rotation is a typed integer in the setter journal. Neither a layout
# cursor increment nor a dialog visibility setter touches LastCreated.
rotation="libNtve_gf_SetDialogItemRotation(DialogControlLastCreated(),180,PlayerGroupAll());"
gap="DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true); offset+=5;"
for action,count in ((rotation+gap,1),(rotation.replace("PlayerGroupAll()","PlayerGroupSingle(2)"),0),
                     (rotation+"DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);",0)):
    script=source.replace("DialogCreate(","int offset;DialogCreate(").replace(button+button,image+action+button)
    state,_=scan(script)
    _,rows=generate("",[],[],expanded=True,scripts=state)
    assert rows.count("RegisteredControl49")==count,rows[:550]

import quickjs
rotation_vm=quickjs.Context()
install(rotation_vm,galaxy("GraphControl49").split("bool UMSF49_FadeMatches")[0])
rotation_vm.eval("""
let journal={mProp:32,mProp32:0},data={kProp32:0};
const UMS_LoadInt=k=>data[k]||0,UMS_LoadBool=k=>false;
const DataTableValueExists=(_,k)=>k in journal,DataTableGetInt=(_,k)=>journal[k];
function verify(){return UMSF49_CheckJournal("k","m",32);}
for(let i=0;i<100;i++){
    data.kProp32=journal.mProp32=i%2?180:0;
    if(verify()!=="")throw Error("saved rotation");
    journal.mProp32+=90;
    if(verify()!=="rotation")throw Error("changed angle");
    journal.mProp32=data.kProp32;
    if(verify()!=="")throw Error("restored angle");
    delete journal.mProp32;
    if(verify()!=="rotation")throw Error("missing angle");
    journal.mProp=0;
    journal.mProp32=0;
    if(UMSF49_CheckJournal("k","m",0)!=="stale rotation")throw Error("stale zero");
    delete journal.mProp32;
    if(UMSF49_CheckJournal("k","m",0)!=="")throw Error("reset angle");
    journal.mProp=32;
}
""")
print("PASS rotation journal x100, zero, missing, changed and per-seat scope")

# Exercise the same reset and replay branches that the mod ships. An
# untouched image is distinct from an explicit zero on a later timeline.
library = (Path(__file__).resolve().parents[1] / "UniversalMultiSave.SC2Mod" /
           "Base.SC2Data" / "LibA55E0401.galaxy").read_text("utf-8-sig")
reset_start = library.index("if ((bits&32)==0 && DataTableValueExists(true,m)")
reset = library[reset_start:library.index("\n        }", reset_start)+10]
apply_start = library.index("if ((bits&32)!=0) {", reset_start)
apply = library[apply_start:library.index("\n    }", apply_start)+6]
rotation_vm.eval("""
let angle, standard;
const c_triggerControlTypeImage=7,c_triggerControlPropertyRotation=8;
const DialogControlGetType=()=>7,UMSX_StandardControl=()=>standard;
const DataTableSetInt=(_,k,v)=>journal[k]=v,DataTableValueRemove=(_,k)=>delete journal[k];
const UMSX_DialogControlSetPropertyAsInt=(id,property,pg,value)=>{
    if (id!==77 || property!==8 || pg!==3) throw Error("wrong mapped target");
    journal.mProp|=32;
    angle=journal.mProp32=value;
};
function restore(bits){
    const k="kProp",m="mProp",pg=3,id=77,save=false;
""" + reset + "\n" + apply + """
}
for(let i=0;i<100;i++){
    standard=true;
    journal={mProp:32,mProp32:91};
    data.kProp32=i%2 ? 0 : 270;
    restore(32);
    if(angle!==data.kProp32 || verify()!=="") throw Error("explicit rotation lost");
    journal.mProp|=256;
    journal.mProp256="caption";
    restore(0);
    if(angle!==0 || journal.mProp!==256 || "mProp32" in journal ||
        journal.mProp256!=="caption") throw Error("future rotation survived");
    standard=false;
    journal={mProp:32,mProp32:175};angle=175;
    restore(0);
    if(angle!==175 || journal.mProp32!==175) throw Error("template angle overwritten");
}
""")
print("PASS stock rotation replay x100, reset after a later write, inherited controls untouched")

caption='libNtve_gf_SetDialogItemText(DialogControlLastCreated(),StringExternal("Score")+IntToText(i),PlayerGroupAll());'
for action, expected in ((caption,1),(caption.replace("IntToText(i)", "ReadAndCreate(i)"),0),
                         (caption.replace("PlayerGroupAll()", "PlayerGroupSingle(1)"),0)):
    state,_=scan(source.replace(button+button,label+action+style+button))
    code,report=generate("",[],[],expanded=True,scripts=state)
    assert report.count("RegisteredControl49")==expected,report[:650]
    if expected:
        verify(code,factories=widget_factories(report.splitlines()),startup=report.splitlines())
print("PASS anonymous localized caption and style require a closed cursor and safe expressions")
