"""Only reconstruct proven UI factories from an editable include."""
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate

root=ET.fromstring("<TriggerData/>")
source="""
struct Hud {
    int[4] lv_box;
    int[4] lv_picture;
};
Hud gv_hud;
void Attach(int p) {
    DialogCreate(65,30,c_anchorCenter,0,0,true);
    gv_hud.lv_box[p]=DialogLastCreated();
    libNtve_gf_CreateDialogItemImage(gv_hud.lv_box[p],30,15,c_anchorTopLeft,0,0,StringToText(""),"a.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_hud.lv_picture[p]=DialogControlLastCreated();
    GrantReward();
}
void Drop(int p) {
    DialogDestroy(gv_hud.lv_box[p]);
}
"""
def prepare(text, main=""):
    return scan_scripts(root,main,{"hud":text})

state=prepare(source)
assert len(state.widget_recipes)==2, state.widget_recipes
code,report=generate("",[],[],expanded=True,scripts=state)
assert "GrantReward" not in code
assert "UMSL47_ChildLive(gv_hud.lv_picture[i0],gv_hud.lv_box[i0])" in code, str(report)[:700]
assert code.index("DialogCreate(65,30") < code.index("libNtve_gf_CreateDialogItemImage(gv_hud.lv_box[i0]")
assert not index(code)["errors"],index(code)["errors"][:2]
assert not prepare(source.replace("65","Compute()")).widget_recipes
assert not prepare(source.replace("GrantReward();","Leak(gv_hud.lv_box[p]);")).widget_recipes
assert not prepare(source, "void Setup(){DialogCreate(1,1,1,1,1,false);Leak(gv_hud);}").widget_recipes
for bad in (source.replace("[p],30","[p+1],30"),source.replace('"a.dds"',"GetImage()"),
            source.replace("GrantReward();","gv_hud.lv_picture[p]=Other();")):
    assert list(prepare(bad).widget_recipes)==["gv_hud.lv_box[]"]
print("PASS AST include recreation orders dialog before child and rejects opaque, aliased or mismatched bindings")
assert not prepare("int c_anchorCenter;"+source).widget_recipes
assert not prepare(source.replace("c_anchorCenter","c_anchorUnknown")).widget_recipes

# Exercise emitted loops with two independent visible slots and two absent ones.
import quickjs
import re
def install_links(vm):
    # This fixture extracts the generated save / prepare bodies in isolation.
    # Include their actual link-pass dependencies too.
    src=code[code.index("int umsl47DialogEpoch;"):code.index("bool UMSL47_DialogSurface")]
    src=re.sub(r"^void (\w+)\(([^)]*)\)",lambda m:
               "function "+m[1]+"("+re.sub(r"\b(?:int|bool|string) ","",m[2])+")",src,flags=re.M)
    vm.eval(re.sub(r"^(\s*)(?:string|int|bool) ",r"\1let ",src,flags=re.M)+"\numsl47DialogEpoch=0;")
vm=quickjs.Context()
install_links(vm)
start=code.rindex("void ",0,code.index("DialogCreate(65"))
from ums_scenario.parser.lexer import pairs, tokens
tail=code[code.index("{",start):]
stream=list(tokens(tail))
body=tail[:stream[pairs(stream)[0]].end]
vm.eval("""
let gv_hud={lv_box:[0,0,0,0],lv_picture:[0,0,0,0]}, errors=[],calls=[],fail=false;
let dialogs=new Set(),controls=new Map(),seq=0;
const Color=()=>1,StringToText=String,IntToString=String;
const c_anchorCenter=4,c_anchorTopLeft=0,c_triggerImageTypeNormal=1,c_triggerBlendModeNormal=0;
let enabled=true,dead=[],claims=new Map(),bad=false;
function UMS_LoadBool(key){ return enabled && /_[13]UILive$/.test(key) }
function UMS_LoadInt(key){return bad?0:(UMS_LoadBool(key.replace("Slot47","UILive"))?2:1)}
function UMSL47_Claim(key,child,id){claims.set(key,id);return id}
function UMSL47_Owns(key,child,id){return claims.get(key)===id}
function UMSL47_DialogDestroy(id){dialogs.delete(id);dead.push(id)}
function UMSL47_DialogControlDestroy(id){controls.delete(id);dead.push(id)}
function UMSL47_ForgetControl(){}
function UMSX_Key(){}
function UMSL47_DialogLive(id){return dialogs.has(id)}
function UMSL47_ImageLive(id){return dialogs.has(controls.get(id))}
function UMSL47_ChildLive(id,d){return UMSL47_ImageLive(id)&&controls.get(id)===d}
function DialogCreate(){if(fail)return 0;dialogs.add(++seq);return seq}
function UMSL47_DialogLastCreated(){return seq}
function libNtve_gf_CreateDialogItemImage(parent){controls.set(++seq,parent);return seq}
function UMSL47_DialogControlLastCreated(){return seq}
function DataTableSetString(_,key,data){errors.push(key)}
function UMSL47_Widget(k,id,control){calls.push(id)}
function restore()"""+re.sub(r"\b(int|string|bool|fixed) ","let ",body))
for i in range(100):
    vm.eval("dialogs.clear();calls=[];restore();restore();")
    assert vm.eval("dialogs.size===2 && calls.length===8 && errors.length===0")
    assert vm.eval("gv_hud.lv_box[0]===0 && gv_hud.lv_picture[2]===0")
    assert vm.eval("[1,3].every(p=>UMSL47_ChildLive(gv_hud.lv_picture[p],gv_hud.lv_box[p]))")
vm.eval("enabled=false;restore();restore();")
assert vm.eval("dead.length===2 && dialogs.size===0 && gv_hud.lv_box.every(id=>!id) && gv_hud.lv_picture.every(id=>!id)")
vm.eval("gv_hud.lv_box[1]=DialogCreate();restore()")
assert vm.eval("dialogs.size===1 && dead.length===2 && !gv_hud.lv_box[1]")
vm.eval("enabled=true;restore();bad=true;restore()")
assert vm.eval("errors.length===8 && dialogs.size===3 && dead.length===2")
vm.eval("errors=[];bad=false;dialogs.clear();fail=true;calls=[];restore()")
assert vm.eval("calls.length===0 && errors.length===4 && errors.every(k=>k==='UMS.VerifyError')")
print("PASS 100 simulated include UI losses, repeated restore, disabled slots and constructor failure")

from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import widget_factories,verify
factories=widget_factories(report.splitlines() if isinstance(report,str) else report)
assert len(factories)==2, factories
verify(code,factories=factories)
for old in ("gv_hud.lv_box[i0]=DialogCreate(65","DialogCreate(65","UMSL47_ChildLive(","libNtve_gf_CreateDialogItemImage("):
    try:
        verify(code.replace(old,"Missing("),factories=factories)
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS packed widget factory inventory requires creation and verification for each reported key")
verify(code.replace("libNtve_gf_CreateDialogItemImage(", "UMSX_libNtve_gf_CreateDialogItemImage("),factories=factories)
try:
    verify(code.replace("gv_hud.lv_box[i0]=DialogCreate(", "gv_other[i0]=DialogCreate("),factories=factories)
except ValueError:
    pass
else:
    raise AssertionError("Mismatched creation target accepted")

# Integrate the actual rewritten assignments, data-table generations and
# generated save/prepare loops. Only the engine and property payload are mocked.
files={"hud":source}
scan_scripts(root,"",files)
hud=files["hud"]
assert not index(hud)["errors"]
def install(text):
    text=re.sub(r"^(?:bool|void|int) (\w+)\(([^)]*)\)",lambda m:
                "function "+m[1]+"("+re.sub(r"\b(?:int|bool|string) ","",m[2])+")",text,flags=re.M)
    vm.eval(re.sub(r"^(\s+)(?:string|int|bool) ",r"\1let ",text,flags=re.M))

vm=quickjs.Context()
install_links(vm)
vm.eval("""
let gv_hud={lv_box:[0,0,0,0],lv_picture:[0,0,0,0]}, errors=[],grants=0;
let engine=new Set(),pictures=new Map(),seq=0,lastBox,lastPicture;
let table=new Map(),bank=new Map(),releases=0;
const Color=()=>1,StringToText=String,IntToString=String;
const c_anchorCenter=4,c_anchorTopLeft=0,c_triggerImageTypeNormal=1,c_triggerBlendModeNormal=0;
function DataTableValueExists(_,k){return table.has(k)}
function DataTableValueRemove(_,k){table.delete(k)}
function DataTableGetInt(_,k){return table.get(k)||0}
function DataTableGetBool(_,k){return !!table.get(k)}
function DataTableSetInt(_,k,v){table.set(k,v)}
function DataTableSetBool(_,k,v){table.set(k,v)}
function DataTableSetString(_,k,v){errors.push([k,v])}
function DialogCreate(){lastBox=++seq;engine.add(lastBox);return lastBox}
function DialogLastCreated(){return lastBox}
function DialogControlLastCreated(){return lastPicture}
function DialogControlGetDialog(id){if(!pictures.has(id))throw Error("stale getter");return pictures.get(id)}
function libNtve_gf_CreateDialogItemImage(parent){
 if(!engine.has(parent))throw Error("missing parent");
 lastPicture=++seq;pictures.set(lastPicture,parent);return lastPicture
}
function DialogDestroy(id){
 if(!engine.delete(id))throw Error("double dialog release");
 for(let [c,d] of pictures)if(d===id)pictures.delete(c)
}
function DialogControlDestroy(id){if(!pictures.delete(id))throw Error("double control release");releases++}
const reverse=new Map();
function UMSX_Key(k,old,id){if(id)reverse.set(k,id);else reverse.delete(k)}
let samples=0;
function UMSX_StockPosition47(id){
 if(!pictures.has(id)||!engine.has(pictures.get(id)))throw Error("stale placement");
 if(![...reverse.values()].includes(id))throw Error("unbound placement");
 samples++;
}
function GrantReward(){grants++}
function UMSL47_ForgetControl(){}
function UMS_SaveInt(k,v){bank.set(k,v)}
function UMS_SaveBool(k,v){bank.set(k,v)}
function UMS_SaveString(k,v){bank.set(k,v)}
function UMS_LoadInt(k){return bank.get(k)||0}
function UMS_LoadBool(k){return !!bank.get(k)}
function UMSL_Widget(k,id,parent,control,save){
 if(!engine.has(parent)||(control&&pictures.get(id)!==parent))throw Error("stale payload");
 if(save)UMS_SaveBool(k+"UILive",true)
}
""")
install(hud[:hud.index("struct Hud")]+hud[hud.index("void Attach"):])
install(Path("ums_scenario/galaxy/ObservedWidget.galaxy").read_text(encoding="utf-8-sig"))
install(code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
install("void restore() "+body)
for i in range(100):
    vm.eval("""
    UMS_AutoSave(); Attach(0); Attach(2); restore(); restore();
    if(engine.size||pictures.size)throw Error("future UI survived");
    Attach(1); UMS_AutoSave();
    seq=gv_hud.lv_box[1]-1; Drop(1); Attach(3);
    restore();restore();
    if(reverse.size!==1 || ![...reverse.values()].includes(gv_hud.lv_picture[1]))throw Error("missing restored binding");
    if(engine.size!==1 || pictures.size!==1 || !engine.has(gv_hud.lv_box[1]) || gv_hud.lv_box[3])
        throw Error("recycled generation collided");
    UMSL47_DialogControlDestroy(gv_hud.lv_picture[1]);
    UMS_AutoSave();
    lastPicture=libNtve_gf_CreateDialogItemImage(gv_hud.lv_box[1]);
    gv_hud.lv_picture[1]=UMSL47_Claim(childKey,true,UMSL47_DialogControlLastCreated());
    restore();restore();
    if(pictures.size||reverse.size||!engine.has(gv_hud.lv_box[1]))throw Error("future child survived");
    Drop(1);
    """.replace("childKey",next(key[:-1]+'_1"' for key,value in factories.items() if value[0]=="Control")))
# One explicit and one rollback-induced control release per cycle.
assert vm.eval("errors.length===0 && grants===400 && releases===200 && samples===100")
from check_compiled import verify_stock_panels
def audit_owned(text):
    stream=list(tokens(text))
    assert verify_stock_panels(stream,pairs(stream),report.splitlines())==1
audit_owned(code)
for invalid in [code.replace("UMSX_Key(","Lost(",1),code.replace(",0,gv_hud.lv_picture[i0]);",",0,gv_hud.lv_picture[1]);"),
                code.replace(",0,0); }",",0,1); }")]:
    try: audit_owned(invalid)
    except ValueError: continue
    raise AssertionError("missing placement binding")
for edit in ("UMSX_StockPosition47(gv_hud.lv_picture[i0]);","UMSX_EndLayout();",
             "UMSX_CheckStock47(k,gv_hud.lv_picture[i0]);","UMSL47_Widget(k,gv_hud.lv_picture[i0],true,true);"):
    try: audit_owned(code.replace(edit,""))
    except ValueError: continue
    raise AssertionError(edit)
print("PASS owned placement requires live child, current generation, matching sample and deferred readback")
print("PASS 100 generated capture/rebuild/retire cycles with recycled dialog and child IDs and no extra reward")

from check_compiled import verify_claims
verify_claims([hud],factories)
for broken in (hud.replace("IntToString(p)","IntToString(q)"),hud+hud,
               hud.replace("UMSL47_Claim(","// UMSL47_Claim(")):
    try:
        verify_claims([broken],factories)
    except ValueError:
        continue
    raise AssertionError("Unverified slot claim")
print("PASS packed ownership requires exactly one field-matched claim with the same array index")

# Repeat with delayed scalar assignments in a script-only map.
source="""
int gv_d;
int gv_c;
void F() {
 DialogCreate(65,30,c_anchorCenter,0,0,true);
 DialogSetImageVisible(DialogLastCreated(),false);
 gv_d=DialogLastCreated();
 DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel);
 DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);
 gv_c=DialogControlLastCreated();
 GrantReward();
}
void Drop(){ DialogDestroy(gv_d); }
"""
files={"hud":source}
state=scan_scripts(root,"",files)
code,report=generate("",[],[],expanded=True,scripts=state)

assert set(state.scalar_widgets)=={"gv_d","gv_c"}
assert report.count("ScalarWidgetFactory\t")==2 and "GrantReward" not in code
assert not index(code)["errors"] and not index(files["hud"])["errors"]
for rejected in (source.replace("gv_d=","Wait(1,c_timeGame);gv_d="),
                 source.replace("gv_d=","GrantReward();gv_d="),
                 source.replace("gv_d=","Alias=DialogLastCreated();gv_d="),
                 source.replace("GrantReward();","other=DialogLastCreated();"),
                 source.replace("GrantReward();","gv_c=Other();")):
    assert not prepare(rejected).scalar_widgets, rejected
assert not prepare(source,"void Unsafe(){Leak(gv_d);}").scalar_widgets
assert not prepare(source+"void Unsafe(){Leak(gv_c);}").scalar_widgets
assert not prepare(source+"void Unsafe(){int copy; copy=gv_d;}").scalar_widgets
vm.eval("""
let gv_d=0,gv_c=0;
grants=0;engine.clear();pictures.clear();table.clear();bank.clear();
const c_triggerControlTypeLabel=4,PlayerGroupAll=()=>1;
function DialogControlCreate(parent){return libNtve_gf_CreateDialogItemImage(parent)}
function DialogSetImageVisible(parent){if(!engine.has(parent))throw Error("bad parent")}
function DialogControlSetVisible(child){if(!pictures.has(child))throw Error("bad child")}
""")
install(files["hud"][files["hud"].index("void F()"):])
install(code[code.index("void UMSX_Scalar"):code.index("void UMS_AutoRefresh")])
install(code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
part=code[code.index("void UMS_AutoPrepareFields"):]
ts=list(tokens(part))
install(part[:ts[pairs(ts)[4]].end])
for i in range(100):
    vm.eval("""
    UMS_AutoSave(); F(); UMS_AutoPrepareFields();
    if(engine.size || pictures.size)throw Error("future window");
    F(); UMS_AutoSave(); Drop();
    seq=gv_d-1;
    table.set("UMS.ui.retired."+(seq+3),true);
    DialogCreate(); UMSL47_DialogLastCreated();
    DialogControlCreate(lastBox); UMSL47_DialogControlLastCreated();
    UMS_AutoPrepareFields(); UMS_AutoPrepareFields();
    if(engine.size!==2||pictures.size!==2||pictures.get(gv_c)!==gv_d)throw Error("wrong generation");
    UMSL47_DialogControlDestroy(gv_c); UMS_AutoPrepareFields();
    if(pictures.size!==2||pictures.get(gv_c)!==gv_d)throw Error("lost child");
    Drop(); UMSL47_DialogDestroy([...engine][0]);
    """)
assert vm.eval("errors.length===0 && grants===200")
print("PASS observed scalar window and child x100 with recycled IDs and no repeated rewards")

# LastCreated deliberately retains the previous successful value on failure.
vm.eval("""
F(); UMS_AutoSave(); Drop();
let goodCreate=DialogCreate, goodControl=DialogControlCreate;
let foreign=DialogCreate();
UMSL47_DialogLastCreated();
DialogCreate=()=>0;
UMS_AutoPrepareFields();
if(!errors.length || engine.size!==1 || !engine.has(foreign) || gv_d===foreign)
    throw Error("failed creation captured stale LastCreated");
DialogCreate=goodCreate;errors=[];
UMS_AutoPrepareFields();
if(errors.length || pictures.get(gv_c)!==gv_d)throw Error("retry failed");
UMSL47_DialogControlDestroy(gv_c);
let sibling=DialogControlCreate(foreign);UMSL47_DialogControlLastCreated();
DialogControlCreate=()=>0;
UMS_AutoPrepareFields();
if(!errors.length || gv_c===sibling || pictures.get(sibling)!==foreign)
    throw Error("stale child claimed");
DialogControlCreate=goodControl;errors=[];
UMS_AutoPrepareFields();
if(errors.length || pictures.get(gv_c)!==gv_d || pictures.get(sibling)!==foreign)
    throw Error("child retry failed");
""")
print("PASS refused stale LastCreated after failed window or child creation, successful retry")

# A live control can have a valid ID and a different parent. Test the
# negation of the whole owner-and-child predicate in the restore pass.
vm.eval("""
pictures.set(gv_c,foreign);
UMS_AutoPrepareFields();
""")
assert vm.eval('errors.some(([k,v])=>k==="UMS.VerifyError" && v.startsWith("Widget recreation failed"))')
print("PASS mismatched owner rejected on readback even when window and child IDs are live")

from check_scalar_widgets import scalar_widgets
scalars=scalar_widgets(report.splitlines())
assert len(scalars)==2
verify(code,scalars=scalars)
for broken in (code.replace("<=0)","<0)"),code.replace("UMSL47_Claim(","WrongClaim("),
               code.replace("UMSX_Scalar","Gone")):
    try:
        verify(broken,scalars=scalars)
    except ValueError:
        continue
    raise AssertionError("Invalid scalar factory accepted")
print("PASS packed scalar callback requires its own field, creation guard and prepare call")

# Two stable slots under one dialog, with setters before each assignment.
family="""
struct Screen { int lv_dialog; int[3] lv_text; };
Screen gv_view;
void CreateBoard() {
 DialogCreate(65,30,c_anchorCenter,0,0,true);
 DialogSetImageVisible(DialogLastCreated(),false);
 gv_view.lv_dialog=DialogLastCreated();
 DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel);
 DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);
 gv_view.lv_text[1]=DialogControlLastCreated();
 DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel);
 DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);
 gv_view.lv_text[2]=DialogControlLastCreated();
 GrantReward();
}
void DropBoard(){ DialogDestroy(gv_view.lv_dialog); }
"""
files={"view":family}
state=scan_scripts(root,"",files)
code,report=generate("",[],[],expanded=True,scripts=state)
assert "gv_view.lv_dialog" in state.scalar_widgets, state.scalar_widgets
assert report.count("ScalarWidgetFactory")==3, report
assert "GrantReward" not in code
from ums_scenario.presentation import binding_key
for slot in (1,2):
    target=f"gv_view.lv_text[{slot}]"
    key=binding_key(target,"Control")
    stamp=f'{target}=UMSL47_Claim("{key}",true,UMSL47_DialogControlLastCreated())'
    assert code.count(stamp)==2 and files["view"].count(stamp)==1
assert "gv_view.lv_text[0]=UMSL47_Claim" not in code
assert code.count("if (i0!=1 && i0!=2)")==2
from check_scalar_widgets import verify_source_claims
records=scalar_widgets(report.splitlines())
verify_source_claims([files["view"],code],records)
for invalid in ("", files["view"].replace("lv_text[1]","lv_text[2]"),
                files["view"].replace("UMSL47_DialogControlLastCreated()", "UMSL47_DialogLastCreated()")):
    try:
        verify_source_claims([invalid,code],records)
    except ValueError:
        continue
    raise AssertionError("restore claim masked missing or incorrect source identity")
print("PASS source registration verified separately from parent and child replay")
sparse=prepare("// 🧭"+chr(10)+family.replace("int[3]", "int[4096]").replace("lv_text[2]","lv_text[4095]"))
sparse_code,_=generate("",[],[],expanded=True,scripts=sparse)
assert sparse_code.count("if (i0!=1 && i0!=4095)")==2
assert len(sparse_code)<len(code)+256
assert not index(sparse_code)["errors"]
assert not index(code)["errors"]
verify(code,scalars=scalar_widgets(report.splitlines()))
assert not prepare(family.replace("lv_text[2]","lv_text[1]")).scalar_widgets
assert not prepare(family.replace("lv_text[2]","lv_text[Next()]")).scalar_widgets
assert not prepare(family.replace("GrantReward();","Leak(gv_view.lv_text[1]);")).scalar_widgets
print("PASS distinct constant UI array members rebound under their observed parent, duplicate and dynamic slots rejected")

vm.eval("""
let gv_view={lv_dialog:0,lv_text:[0,0,0]};
engine.clear();pictures.clear();table.clear();bank.clear();grants=0;errors=[];
""")
install(files["view"][files["view"].index("void CreateBoard()"):])
install(code[code.index("void UMSX_Scalar"):code.index("void UMS_AutoRefresh")])
install(code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
part=code[code.index("void UMS_AutoPrepareFields"):]
ts=list(tokens(part))
install(part[:ts[pairs(ts)[4]].end])
vm.eval("""
CreateBoard(); UMS_AutoSave();
for(let cycle=0;cycle<100;cycle++) {
    const slot=1+cycle%2, sibling=gv_view.lv_text[3-slot], owner=gv_view.lv_dialog;
    UMSL47_DialogControlDestroy(gv_view.lv_text[slot]);
    UMS_AutoPrepareFields(); UMS_AutoPrepareFields();
    if(gv_view.lv_dialog!==owner || gv_view.lv_text[3-slot]!==sibling ||
        pictures.get(gv_view.lv_text[slot])!==owner || pictures.size!==2)throw Error("slot not restored");
    DropBoard();
    UMS_AutoPrepareFields(); UMS_AutoPrepareFields();
    let [unused,first,second]=gv_view.lv_text;
    if(unused||first===second||pictures.size!==2||engine.size!==1||
       pictures.get(first)!==gv_view.lv_dialog||pictures.get(second)!==gv_view.lv_dialog)
       throw Error("array ownership");
}
""")
assert vm.eval("errors.length===0 && grants===1")
print("PASS parent and two labels recreated x100 without stale ID reads or reward duplication")

from ums_scenario.frontend.recovery_ast import parent_recipe
from ums_scenario.presentation import binding_key
uid=binding_key("gv_d","Dialog")
claimed=f'UMSL47_Claim("{uid}",false,UMSL47_DialogLastCreated())'
menu=source.replace("DialogSetImageVisible(DialogLastCreated(),false);","").replace("gv_d=DialogLastCreated()","gv_d="+claimed)
result=parent_recipe(menu,"gv_d")
assert result and claimed in result[1]
for bad in [claimed.replace(uid,"Other"),claimed.replace("false","true"),
            claimed.replace("false","GrantReward()"),claimed.replace("Created()","Created(0)")]:
    assert not parent_recipe(menu.replace(claimed,bad),"gv_d")
print("PASS suspended image accepts only its own typed generation claim with a zero-argument getter")

# A panel with its own lifetime across a wait is replayed by the phase
# worker. The generic widget pass must not create it a second time.
transient=source.replace("GrantReward();","Wait(0.5,c_timeGame); DialogDestroy(gv_d);")
assert not prepare(transient).scalar_widgets
print("PASS single owner for wait-spanning panels retired by their own handler")

variant="""
int gv_panel;
void Animation(bool show) {
    DialogCreate(200,200,c_anchorCenter,0,0,true);
    gv_panel=DialogLastCreated();
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    if (show) {
        libNtve_gf_CreateDialogItemImage(DialogLastCreated(),30,15,c_anchorTopLeft,0,0,StringToText(""),"a.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    }
    Wait(0.25,c_timeGame);
    DialogSetPosition(DialogLastCreated(),c_anchorTop,4,8);
    Wait(0.5,c_timeGame);
}
void Cleanup() { DialogDestroy(gv_panel); }
"""
files={"view":variant}
state=scan_scripts(root,"",files)
assert "gv_panel" in state.observed_widgets and not state.scalar_widgets
from ums_scenario.frontend.recovery_ast import _worker_parser
parser,_=_worker_parser()
observed=files["view"].split("void Animation",1)[1].split("void Cleanup",1)[0]
assert parser.get("umsTransientPanel")("void Animation"+observed)
assert not parser.get("umsTransientPanel")(variant[variant.index("void Animation"):])
print("PASS image variant remains with its phase worker, unstamped handlers cannot use the runtime proof")

# Scalar children inside a record need ownership independent of the window.
record_source="""
struct Menu { int lv_window; int lv_button; };
Menu gv_menu;
void OpenMenu() {
    DialogCreate(65,30,c_anchorCenter,0,0,true);
    gv_menu.lv_window=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Caption",PlayerGroupAll());
    gv_menu.lv_button=DialogControlLastCreated();
    GrantReward();
}
void DropMenu(){ DialogDestroy(gv_menu.lv_window); }
"""
files={"hud":record_source}
state=scan_scripts(root,"",files)
child_key="gv_menu.lv_button"
assert state.scalar_widgets[child_key][0]=="gv_menu.lv_window",state.scalar_widgets
code,report=generate("",[],[],expanded=True,scripts=state)
assert "GrantReward" not in code and not index(code)["errors"]
for bad in ("Leak(gv_menu);","gv_menu=OtherMenu();","gv_menu.lv_button=ReadAlias();",
            "Leak(gv_menu.lv_button);","gv_menu.lv_button=DialogControlLastCreated();"):
    assert child_key not in prepare(record_source.replace("GrantReward();",bad)).scalar_widgets,bad
assert child_key not in prepare(record_source,"void Other(){Leak(gv_menu);}").scalar_widgets
assert child_key not in prepare(record_source.replace("int lv_button","fixed lv_button")).scalar_widgets
assert child_key not in prepare(record_source.replace('"Caption"', "ChooseStyle()")).scalar_widgets
print("PASS record children exclude escaped parents, dynamic styles, foreign writes and non-int members")

vm.eval("""
let gv_menu={lv_window:0,lv_button:0};
let styles=new Map();
function libNtve_gf_SetDialogItemStyle(c,style){
 if(!pictures.has(c))throw Error("stale style setter");
 styles.set(c,style)
}
engine.clear();pictures.clear();table.clear();bank.clear();grants=0;errors=[];
""")
install(files["hud"][files["hud"].index("void OpenMenu()"):])
install(code[code.index("void UMSX_Scalar"):code.index("void UMS_AutoRefresh")])
install(code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
part=code[code.index("void UMS_AutoPrepareFields"):]
ts=list(tokens(part))
install(part[:ts[pairs(ts)[4]].end])
vm.eval("""
OpenMenu(); UMS_AutoSave();
for(let i=0;i<100;i++){
 const owner=gv_menu.lv_window;
 UMSL47_DialogControlDestroy(gv_menu.lv_button);
 UMS_AutoPrepareFields(); UMS_AutoPrepareFields();
 if(owner!==gv_menu.lv_window || pictures.size!==1 || pictures.get(gv_menu.lv_button)!==owner ||
    styles.get(gv_menu.lv_button)!=="Caption")throw Error("record control lost");
 DropMenu(); UMS_AutoPrepareFields(); UMS_AutoPrepareFields();
 if(engine.size!==1 || pictures.size!==1 || pictures.get(gv_menu.lv_button)!==gv_menu.lv_window)
    throw Error("record window lost");
}
""")
assert vm.eval("errors.length===0 && grants===1")
print("PASS record control and window loss x100 with independent child creation, style and no duplicate rewards")

# Extending a projection through the priority setter must not lose the
# already bound controls when the next child is faded before registration.
fading=record_source.replace("int lv_window;", "int lv_window; int lv_hit;").replace("GrantReward();", """
    libNtve_gf_SetDialogItemRenderPriority(DialogControlLastCreated(),550,PlayerGroupAll());
    DialogControlCreate(gv_menu.lv_window,c_triggerControlTypeButton);
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,100.0);
    gv_menu.lv_hit=DialogControlLastCreated();
    GrantReward();
""")
projected=prepare(fading).scalar_widgets
assert set(projected)=={"gv_menu.lv_window","gv_menu.lv_button","gv_menu.lv_hit"},projected
for field in ("gv_menu.lv_window","gv_menu.lv_hit"):
    body=projected[field][1]
    assert body.count("UMSX_Fade(")==1 and "DialogControlFadeTransparency(" not in body
    assert "GrantReward" not in body and body.index("UMSX_Fade(")<body.index("gv_menu.lv_hit=")
timed=prepare(fading.replace("0.0,100.0", "2.0,100.0")).scalar_widgets
assert set(timed)=={"gv_menu.lv_window","gv_menu.lv_button"}
print("PASS priority and instant fade preserve stamped siblings, timed fades stay with the owner")

clock_label="""
struct Clock { int panel; int label; };
Clock gv_clock;
void Show(int secs) {
    DialogCreate(70,50,c_anchorTop,0,0,true);
    gv_clock.panel=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),60,40,c_anchorTop,0,0,TextTimeFormat(StringToText("<sec2/>"),secs),ColorWithAlpha(0,0,0,0),false,2.0);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Bold",PlayerGroupAll());
    gv_clock.label=DialogControlLastCreated();
    GrantReward();
}
void Close(){ DialogDestroy(gv_clock.panel); }
"""
clock=prepare(clock_label)
clock_code,_=generate("",[],[],expanded=True,scripts=clock)
assert not index(clock_code)["errors"]
for save in ("true","false"):
    assert f"UMSL47_Widget(k,gv_clock.label,true,{save});" in clock_code
assert set(clock.scalar_widgets)=={"gv_clock.panel","gv_clock.label"},clock.scalar_widgets
for _,body,_ in clock.scalar_widgets.values():
    assert 'StringToText("")' in body and 'TextTimeFormat' not in body and 'secs' not in body
    assert "GrantReward" not in body and '"Bold"' in body
for bad in (clock_label.replace("secs),","Reward()),"), clock_label.replace("false,2.0","true,2.0"),
            clock_label.replace("gv_clock.label=DialogControlLastCreated();",""),
            clock_label.replace("gv_clock.label=","Wait(0,c_timeGame);gv_clock.label=")):
    assert not prepare(bad).scalar_widgets
print("PASS stamped timer caption uses captured text without original stack, anonymous labels and writeouts excluded")

from ums_scenario.analysis.actions import route_observers
overlay="""int gv_screen;
int gv_image;
void InitOverlay(){
    DialogCreate(500,250,c_anchorCenter,0,0,true);
    gv_screen=DialogLastCreated();
    DialogSetImageVisible(DialogLastCreated(),false);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),500,250,c_anchorCenter,0,0,StringToText(""),"blank.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    libNtve_gf_SetDialogItemAcceptMouse(DialogControlLastCreated(),false,PlayerGroupAll());
    gv_image=DialogControlLastCreated();
    GrantReward();
}
void DestroyOverlay(){DialogDestroy(gv_screen);}
"""
for flag in ("true","false"):
    state=prepare(overlay.replace("(),false,PlayerGroupAll()", "(),"+flag+",PlayerGroupAll()"))
    assert set(state.scalar_widgets)=={"gv_screen","gv_image"}
    for _,body,_ in state.scalar_widgets.values():
        routed=route_observers(body)
        setter="UMSX_libNtve_gf_SetDialogItemAcceptMouse(DialogControlLastCreated(),"+flag+",PlayerGroupAll())"
        assert routed.count(setter)==1 and "GrantReward" not in routed
        assert routed.index("CreateDialogItemImage(")<routed.index(setter)<routed.index("gv_image=")
for bad in (overlay.replace("false,PlayerGroupAll()", "ReadMouse(),PlayerGroupAll()"),
            overlay.replace("PlayerGroupAll()", "PlayerGroupSingle(2)"),
            overlay.replace("DialogControlLastCreated(),false", "gv_other,false"),
            "void libNtve_gf_SetDialogItemAcceptMouse(int i,bool b,playergroup g){}"+overlay):
    assert "gv_image" not in prepare(bad).scalar_widgets
print("PASS overlay mouse hit testing is replayed once on a freshly created child, opaque arguments rejected")
