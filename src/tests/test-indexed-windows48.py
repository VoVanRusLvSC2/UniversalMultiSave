import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import verify_worker
root=ET.fromstring("<TriggerData/>")
def row(i):
    return f"""
    DialogCreate(200,100,c_anchorLeft,0,-50,true);
    gv_ui.lv_win[{i}]=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),170,70,c_anchorTopLeft,15,15,StringExternal("Param/Value/ABC"),ColorWithAlpha(0,0,0,0),false,2.0);
    gv_ui.lv_text[{i}]=DialogControlLastCreated();
"""
src="""struct Menu { int[4] lv_win; int[4] lv_text; };
Menu gv_ui;
void Build() {
"""+row(1)+row(3)+"""
}
void Drop(int i){DialogDestroy(gv_ui.lv_win[i]);}
"""
def prepare(s):
    return scan_scripts(root,"",{"menu":s})
state=prepare(src)
from ums_scenario.presentation import binding_key

code,report=generate("",[],[],expanded=True,scripts=state)
verify_worker(code)
assert report.count("ScalarWidgetFactory") == 4
assert "Supported\tDialog\tgv_ui.lv_win[i0]\tRegistered window surface." in report
assert "Supported\tControl\tgv_ui.lv_text[i0]\tRegistered stock control. Reconstruction routes: 2." in report
for i in (1,3):
    assert f"RegisteredWindow49\tDialog\tgv_ui.lv_win[{i}]\t" in report
assert "No reconstruction route." not in report
assert code.split("void UMSF48_WidgetFades")[0].count("if (i0!=1 && i0!=3)") == 4
assert code.count("if (i0!=1 && i0!=3)") == 4
assert 'UMSX_Bind(21,TriggerCreate("UMSF48_PauseFades"))' in code
assert 'UMSX_Bind(22,TriggerCreate("UMSF48_ResumeFades"))' in code
for i in (1,3):
    window=f"gv_ui.lv_win[{i}]"
    child=f"gv_ui.lv_text[{i}]"
    owner=binding_key(window,"Dialog")
    key=binding_key(child,"Control")
    assert f'UMSL47_Claim("{owner}",false,UMSL47_DialogLastCreated())' in code
    assert f'UMSL47_Claim("{key}",true,UMSL47_DialogControlLastCreated())' in code
    fades = code.split("void UMSF48_WidgetFades")[1]
    assert f'UMSL47_Owns("{key}",true,id)' in fades
    assert "gv_ui.lv_text[i0]" not in fades
    assert f'UMSL47_ChildLive({child},{window})' in code
    assert f'UMSL47_ChildLive({child},gv_ui.lv_win[{4-i}])' not in code
for bad in (src.replace("lv_text[3]","lv_text[1]"),src.replace("lv_win[3]","lv_win[1]"),
            src.replace("[3]","[4]"),src.replace("lv_win[3]","lv_win[GetSlot()]"),
            src.replace("void Drop","void Replace(){gv_ui.lv_text[2]=gv_ui.lv_text[1];} void Drop"),
            src.replace("void Drop","void Replace(){gv_ui.lv_text[2]=8;} void Drop"),
            src.replace("void Drop","void Replace(){gv_ui.lv_text[1]=Other();} void Drop")):
    assert not prepare(bad).scalar_widgets
print("PASS sparse indexed windows, child identity, dynamic and conflicting writers")

# Validate the independent recovery path against the complete window factory.
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_scalar_widgets import scalar_widgets, verify_scalar_widgets, verify_widget_preflight
from ums_scenario.parser.lexer import tokens, pairs

def check(source):
    stream=list(tokens(source))
    fields=scalar_widgets(report.splitlines())
    verify_scalar_widgets(stream,pairs(stream),fields)
    assert verify_widget_preflight(stream,pairs(stream),report.splitlines(),fields)==len(fields)

from ums_scenario.verification.widget_fades import verify_widget_fades


def check_fades(source):
    stream = list(tokens(source))
    return verify_widget_fades(stream, pairs(stream), report.splitlines())


from ums_scenario.verification.vacant_slots import verify_vacant_slots

assert verify_vacant_slots(list(tokens(code)),report.splitlines()) == 2
for damaged in (code.replace("gv_ui.lv_text[i0]=0;", "gv_ui.lv_text[i0]=1;"),
                code.replace("!UMSL48_VacantRecord(k)", "false"),
                code.replace("i0!=3", "i0!=2")):
    try:
        verify_vacant_slots(list(tokens(damaged)),report.splitlines())
    except ValueError as exc:
        assert "vacant UI route" in str(exc)
    else:
        raise AssertionError("Invalid vacant UI route accepted")

assert check_fades(code) == 2
for damaged in (code.replace(f'UMSL47_Owns("{key}",true,id)', 'UMSL47_ImageLive(id)'),
                code.replace("UMSF48_WidgetFades(false)", "UMSF48_WidgetFades(true)"),
                code.replace("UMSX_HoldControl(id,pause);", "")):
    try:
        check_fades(damaged)
    except ValueError:
        pass
    else:
        raise AssertionError("Corrupt fade route accepted")
print("PASS animation audit rejects a lost ownership check, missing hold and inverted resume")

check(code)
try:
    check(code.replace(f'UMSL48_WidgetRecord(k,"{owner}")','UMSL48_WidgetRecord(k,"")'))
except ValueError as exc:
    assert "preflight" in str(exc)
else:
    raise AssertionError("detached child preflight accepted")
for old,new in (("CreateDialogItemLabel(gv_ui.lv_win[1]", "CreateDialogItemLabel(gv_ui.lv_win[3]"),
                (f"UMSL47_DialogLive(gv_ui.lv_win[3])) {{ UMSX_Scalar{key}",
                 f"UMSL47_DialogLive(gv_ui.lv_win[1])) {{ UMSX_Scalar{key}")):
    assert old in code
    try:
        check(code.replace(old,new))
    except ValueError as exc:
        assert "parent" in str(exc)
    else:
        raise AssertionError("incorrect owner accepted")
print("PASS mismatched child constructors and generation guards rejected")

from widget_vm48 import widget_vm,install

files={"menu":src}
scan_scripts(root,"",files)
hud=files["menu"]
vm=widget_vm(code)
vm.eval("""
let gv_ui={lv_win:[0,0,0,0],lv_text:[0,0,0,0]};
const c_anchorLeft=1, ColorWithAlpha=Color, StringExternal=String;
const libNtve_gf_CreateDialogItemLabel=libNtve_gf_CreateDialogItemImage;
""")
install(vm,hud[:hud.index("struct Menu")]+hud[hud.index("void Build"):])
install(vm,Path("ums_scenario/galaxy/ObservedWidget.galaxy").read_text(encoding="utf-8-sig"))
install(vm,code[code.index("void UMSX_Scalar"):code.index("void UMSL47_ForgetControl")])
install(vm,code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
install(vm,code[code.index("void UMS_AutoPrepareFields"):code.index("void UMS_BindScenario")])
for cycle in range(100):
    vm.eval("""
    UMS_AutoSave(); Build(); UMS_AutoPrepareFields(); UMS_AutoPrepareFields();
    if(engine.size || pictures.size)throw Error("future UI leaked");
    Build(); UMS_AutoSave();
    Drop(1); UMSL47_DialogControlDestroy(gv_ui.lv_text[3]);
    UMS_AutoPrepareFields(); UMS_AutoPrepareFields();
    if(engine.size!==2 || pictures.size!==2)throw Error("duplicate or lost UI");
    for(let i of [1,3]){
        if(pictures.get(gv_ui.lv_text[i])!==gv_ui.lv_win[i])throw Error("wrong parent");
        Drop(i);
    }
    if(errors.length)throw Error(JSON.stringify(errors));
    seq=0;
    """)
print("PASS sparse windows x100, future retirement, parent and child loss, reused IDs")

# Exercise the mod clock together with the emitted hold/release callbacks.
import re
from tracked_source import tracked_source
runtime=tracked_source()
for fn in ("UMSX_FadeValue","UMSX_MarkFade","UMSX_HoldControl","UMSX_FadeIO"):
    body=re.search(r"^\w+ "+fn+r"\(.*?^}",runtime,re.S|re.M)[0]
    install(vm,body.replace("fixed ","int ").replace("playergroup ","int "))
vm.eval("""
let time=5, uxHeld=true, uxReplayed=0, uxSkipped=0, fades=[];
const c_maxPlayers=4,GameGetMissionTime=()=>time,PlayerGroupSingle=p=>p;
const DataTableGetFixed=DataTableGetInt,DataTableSetFixed=DataTableSetInt;
const UMS_LoadReal=UMS_LoadInt,UMS_SaveReal=UMS_SaveInt;
function DialogControlFadeTransparency(id,p,left,value){fades.push([id,p,left,value]);}
Build();
let old=gv_ui.lv_text[1];
function bindFade(id) {
    bank.set("animF",80); bank.set("animleft",4); bank.set("animnow",20);
    UMSX_FadeIO("anim","UMS.fade."+id+".1",id,1,false);
}
bindFade(old);
time=6;
UMSF48_PauseFades(false,true);
if(fades.length!==2 || fades[1].join()!==[old,1,0,35].join())throw Error("pause");
Drop(1);Drop(3);Build();
let current=gv_ui.lv_text[1];
bindFade(current);
fades=[];uxHeld=false;
UMSF48_ResumeFades(false,false);
UMSF48_ResumeFades(false,true);
if(fades.length!==1 || fades[0].join()!==[current,1,4,80].join())throw Error("resume");
// Keep both children live but point slot 1 at the ID owned by slot 3.
// A fallback over the entire array would pause slot 3 twice.
let sibling=gv_ui.lv_text[3], visited=[];
gv_ui.lv_text[1]=sibling;
gv_ui.lv_text[2]=sibling; // a stale reference in a cell with no constructor
table.set("UMS.fadeEnd."+sibling,10);
let hold=UMSX_HoldControl;
UMSX_HoldControl=(id,pause)=>visited.push(id);
UMSF48_PauseFades(false,true);
if(visited.join()!==String(sibling))throw Error("foreign fade reached "+visited);
UMSX_HoldControl=hold;
gv_ui.lv_text[1]=current;
UMS_AutoPrepareFields();
if(gv_ui.lv_text[2]!==0 || gv_ui.lv_text[3]!==sibling || !pictures.has(sibling))throw Error("gap cleanup");
Drop(1);Drop(3);UMSF48_ResumeFades(false,true);
if(fades.length!==1)throw Error("retired animation");
""")
print("PASS active fade resumes once on replacement handle and ignores retired controls")

# Run the emitted preflight against the same captured bank. A missing
# boolean must be distinguishable from an explicitly absent widget.
install(vm,Path("ums_scenario/galaxy/GraphControl49.galaxy").read_text().replace("string issue;", 'string issue="";'))
install(vm,Path("ums_scenario/galaxy/WidgetPreflight.galaxy").read_text(encoding="utf-8-sig"))
window=Path("ums_scenario/galaxy/RegisteredWindow49.galaxy").read_text(encoding="utf-8-sig")
install(vm,window[window.index("bool UMSF49_WindowSurface("):])
vm.set("windowKeys",",".join(binding_key(f"gv_ui.lv_win[{i}]","Dialog") for i in (1,3)))
tail=code[code.index("bool UMS_AutoCheckFields"):]
body=list(tokens(tail))
install(vm,tail[:body[pairs(body)[next(i for i,t in enumerate(body) if t.text=="{")]].end])
vm.eval("""
const c_triggerControlTypeLabel=2,c_triggerControlTypeButton=1,c_triggerControlTypeCheckBox=4,c_triggerControlTypeEditBox=7;
function UMSX_ControlPayload(k){return bank.has(k+"Prop16")}
function UMSX_FadePayload(k){return !bank.has(k+"F")}
const libA55E0401_gv_ums_src=1,libA55E0401_gv_ums_sec="test";
const UMSX_BankKeyExists=(b,s,k)=>["B","I"].includes(k[0])&&bank.has(k.slice(1));
const UMS_LoadString=k=>bank.get(k);
function verifyExpected(ok) {
    let count=seq;
    if(UMS_AutoCheckFields(false,true)!==ok || seq!==count)throw Error(JSON.stringify(errors));
    errors.length=0;
}
Build(); UMS_AutoSave();
// The lifetime mock above records presence only. Supply the mod's
// window surface for both literal slots, initially without active seats.
for(const key of windowKeys.split(",")){
    bank.set(key+"Seats47",1);bank.set(key+"UID47",7);
    bank.set(key+"surfmode",1);bank.set(key+"surfChannel","0 2");bank.set(key+"surfOrder","0");
}
verifyExpected(true);
let gapKeys=[...bank.keys()].filter(k=>k.endsWith("_2UILive"));
if(gapKeys.length!==2)throw Error(JSON.stringify([...bank.keys()]));
for(let key of gapKeys){
    bank.delete(key);verifyExpected(false);
    bank.set(key,true);verifyExpected(false);
    bank.set(key,false);verifyExpected(true);
}
""")
vm.set("parentKey",binding_key("gv_ui.lv_win[1]","Dialog"))
vm.set("childKey",binding_key("gv_ui.lv_text[1]","Control"))
vm.eval("""
// Source seats 1 and 3. Explicit false is a valid hidden window.
bank.set(parentKey+"Seats47",11);
bank.set(parentKey+"show1",false);
bank.set(parentKey+"show3",true);
verifyExpected(false); // entire child record missing
bank.set(childKey+"Seats48",11);
for(let p of [1,3]){
    bank.set(childKey+"u"+p+"Type",3);
    const k=childKey+"u"+p;
    bank.set(k+"Flags",p===1 ? 10 : 15);
    bank.set(k+"full",1);bank.set(k+"pos","1 0 0 0");bank.set(k+"HasW",true);
    bank.set(k+"Prop",16);bank.set(k+"Prop16","caption");
}
verifyExpected(true);
for(let [suffix,value] of [["Seats48",0],["Seats48",3],["u1Type",0],["u3Type",4],
                           ["u2Type",3],["u1Flags",0],["u1Flags",1],["u3Flags",4],["u1Flags",16]]){
    let k=childKey+suffix, old=bank.get(k);
    bank.set(k,value);verifyExpected(false);
    bank.set(k,old);
}
bank.delete(childKey+"u1Flags");verifyExpected(false);
bank.set(childKey+"u1Flags",0);
bank.delete(childKey+"Seats48"); // old control with a known parent roster
verifyExpected(true);
bank.delete(childKey+"u3Type");verifyExpected(false);
bank.set(childKey+"u3Type",3);
verifyExpected(true);
for(let p of [1,3]){
    let k=parentKey+"show"+p, old=bank.get(k);
    bank.delete(k);verifyExpected(false);
    bank.set(k,old);verifyExpected(true);
}
for(let mask of [0,2,17,-1]){
    bank.set(parentKey+"Seats47",mask);verifyExpected(false);
}
for(let p of [1,3]){
    bank.delete(childKey+"u"+p+"Type");
    bank.delete(childKey+"u"+p+"Flags");
}
bank.set(parentKey+"Seats47",1);verifyExpected(true);
bank.delete(parentKey+"Seats47");verifyExpected(false);
bank.set(parentKey+"Slot47",1); bank.set(parentKey+"UILive",false);
verifyExpected(false);
bank.set(childKey+"Slot47",1);bank.set(childKey+"UILive",false);
bank.set(parentKey+"Empty49",1);
verifyExpected(true);
bank.delete(childKey+"UILive");verifyExpected(false);
bank.set(childKey+"UILive",true);verifyExpected(false);
bank.set(childKey+"Slot47",3);verifyExpected(false);
""")
print("PASS emitted UI preflight rejects orphaned children and missing or contradictory flags")

flat=src.replace("struct Menu { int[4] lv_win; int[4] lv_text; };\nMenu gv_ui;", "int[4] gv_win; int[4] gv_text;").replace("gv_ui.lv_","gv_")
nested=src.replace("Menu gv_ui;", "struct Screen { Menu lv_menu; }; Screen gv_ui;").replace("gv_ui.lv_", "gv_ui.lv_menu.lv_")

extra=row(2)[row(2).index("    libNtve"):].replace("gv_ui.lv_","gv_")
uneven=flat.replace(row(1).replace("gv_ui.lv_","gv_"),row(1).replace("gv_ui.lv_","gv_")+extra)
for variant,count in ((flat,4),(nested,4),(uneven,5),(src.replace("lv_text[3]","lv_text[2]"),4)):
    state=prepare(variant)
    code,report=generate("",[],[],expanded=True,scripts=state)
    verify_worker(code)
    assert report.count("ScalarWidgetFactory")==count
    check(code)
    if variant==uneven:
        assert "UMSL47_ChildLive(gv_text[2],gv_win[1])" in code
        assert "UMSL47_ChildLive(gv_text[2],gv_win[2])" not in code
    elif variant not in (flat,nested):
        assert "UMSL47_ChildLive(gv_ui.lv_text[2],gv_ui.lv_win[3])" in code
for variant in (flat+"void Use(){Escape(gv_win);}",nested+"void Use(){Escape(gv_ui.lv_menu);}"):
    assert not prepare(variant).scalar_widgets
print("PASS global arrays, nested records, unequal child counts, distinct indices and escaped owners")

animated=flat.replace("void Build() {","void Build() { int i; Wait(0.5,c_timeGame);")
animated=animated.replace("}\nvoid Drop", """
    i=3;
    for (;i<4;i+=1) {
        DialogControlFadeTransparency(gv_text[i],PlayerGroupAll(),0.3,100.0);
        libNtve_gf_SetDialogItemRotation(gv_text[i],180,PlayerGroupAll());
    }
    Wait(0.3,c_timeGame);
}
void Drop""")
family=prepare(animated).scalar_widgets
assert family and all("FadeTransparency" not in body and "Rotation" not in body
                      for body in family["gv_win[]"][1].values())
for wrong in (animated.replace("i<4","i<5"),animated.replace("i+=1","i+=2"),
              animated.replace("gv_text[i]","other[i]"),animated.replace("180,","Reward(),")):
    assert not prepare(wrong).scalar_widgets
print("PASS bounded animation loops remain outside widget reconstruction and cannot escape family slots")
