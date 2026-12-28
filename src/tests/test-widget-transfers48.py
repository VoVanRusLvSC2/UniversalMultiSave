"""Exercise an indexed control passed from a local array into a sleeping worker."""
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.templates import galaxy
from ums_scenario.waits import expand_waits
from widget_vm48 import widget_vm, install

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_claims, widget_factories, verify

source = """
int[3] gv_window;
trigger gt_Show;
trigger auto_Update_Trigger = null;
int auto_Update_target;
void Update (int target) {
    auto_Update_target = target;
    if (auto_Update_Trigger == null) {
        auto_Update_Trigger = TriggerCreate("auto_Update_TriggerFunc");
    }
    TriggerExecute(auto_Update_Trigger, false, false);
}
bool auto_Update_TriggerFunc(bool testConds, bool runActions) {
    int target = auto_Update_target;
    Wait(0.5,c_timeGame);
    libNtve_gf_SetDialogItemText(target,StringToText("done"),PlayerGroupAll());
    return true;
}
bool gt_Show_Func(bool testConds,bool runActions) {
    int[3] labels;
    int i;
    int dx;
    if (!runActions) {return true;}
    dx=0;
    i=1;
    if (i>0) {
    DialogCreate(1,1,c_anchorCenter,0,0,true);
    gv_window[i]=DialogLastCreated();
    dx += 1;
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),30,10,c_anchorCenter,0,-1,PlayerName(i),Color(100,100,100),false,0.0);
    labels[i]=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),10,10,c_anchorCenter,0,0,StringToText(""),"art",c_triggerImageTypeNormal,false,libNtve_gf_ConvertPlayerColorToColor(PlayerGetColorIndex(i,false)),c_triggerBlendModeNormal);
    }
    Wait(1.0,c_timeGame);
    Update(labels[i]);
    return true;
}
void Drop(int i){DialogDestroy(gv_window[i]);}
void Init () {gt_Show=TriggerCreate("gt_Show_Func");}
"""


def scan(src):
    root=ET.fromstring("<TriggerData><Root/></TriggerData>")
    files={Path("hud.galaxy"):src}
    return scan_scripts(root,"",files),root,files


state,root,files=scan(source)
# Only caption changes are covered by the label constructor. Passing an
# alias into a sleeping worker must not hide a different property write.
assert any(row[0]=="c_triggerControlTypeLabel" for row in state.registered_effects.values()),state.registered_effects
other=scan(source.replace('libNtve_gf_SetDialogItemText(target,StringToText("done"),PlayerGroupAll())','DialogControlSetEnabled(target,PlayerGroupAll(),false)'))[0]
assert other.control_locals==state.control_locals
assert not any(row[0]=="c_triggerControlTypeLabel" for row in other.registered_effects.values())
assert state.control_locals=={"gt_Show_Func":{"labels"},"auto_Update_TriggerFunc":{"target"}},state.control_locals
for broken in (source.replace("Update(labels[i]);","Update(labels[i]); Update(47);"),
               source.replace("auto_Update_target = target;", "auto_Update_target = target;auto_Update_target=8;"),
               source.replace("auto_Update_target = target;", "target=1;auto_Update_target = target;"),
               source.replace("dx += 1;", "i += 1;"),
               source.replace("Wait(0.5","target=4;Wait(0.5"),
               source.replace("labels[i]=", "labels[2]=")):
    assert not scan(broken)[0].control_locals
external={Path("source"):source,Path("other"):"void Other(){Update(7);}"}
assert not scan_scripts(ET.fromstring("<TriggerData/>"),"",external).control_locals
hud=next(iter(files.values()))
_,runtime,wait_report=expand_waits(root,"",local_files=files,control_locals=state.control_locals)
assert wait_report.count("CustomWait")==2,wait_report
assert "target=uwDatacontrol" in runtime and "labels[1]=uwDatacontrol" in runtime
assert "i=uwDatacontrol" not in runtime
code,report=generate("",[],[],expanded=True,scripts=state,index_controls=True)
assert report.count("AnonymousWidget48")==2
assert not index(code)["errors"]
factories=widget_factories(report.splitlines())
verify_claims([runtime,*files.values()],factories,report.splitlines())
rows=(report+"\n"+wait_report).splitlines()
counts={}
verify(runtime+code,factories=factories,startup=rows,inventory=counts)
assert counts["waitControls"]==4
for before,after in (("target=uwDatacontrol","target=uwDataint"),("UMSW_Key(uwDatacontrol1[i]));","IntToString(uwDatacontrol1[i]));"),
                    ("if (UMSL47_Owns(k,true,","if (Other(k,true,")):
    try:
        verify((runtime+code).replace(before,after),factories=factories,startup=rows)
    except ValueError:
        continue
    raise AssertionError("unverified control transfer "+before)


def body(src,fn):
    start=src.index("{",src.index("void "+fn+"("))
    stream=list(tokens(src[start:]))
    return src[start:start+stream[pairs(stream)[0]].end]


vm=widget_vm(code)
install(vm,hud[:hud.index("int[3] gv_window")]+hud[hud.index("void Drop"):hud.index("void Init")])
for name in state.anonymous_widgets:
    vm.eval("let "+name[:-2]+"=[0,0,0];")
install(vm,galaxy("ObservedWidget"))
install(vm,galaxy("WaitControl48"))
assert 'UMSW48_ValidControl(k+"control1")' in runtime
install(vm,galaxy("WidgetContent48").replace("text UMSL48_Caption","void UMSL48_Caption").replace("color UMSL48_Tint","void UMSL48_Tint"))
vm.eval("let uwButtonIds=[],uwButtonKeys=[],uwButtonCount=0;")
ctrl=galaxy("ControlIndex")
install(vm,ctrl[ctrl.index("void UMSW_ResetButtons"):].replace("string UMSW_Key","void UMSW_Key"))
for fn in ("UMS_AutoRefresh","UMS_AutoSave","UMS_AutoPrepareFields"):
    install(vm,"void "+fn+"() "+body(code,fn))
install(vm,"void transfer(int i,string key,bool save) "+body(runtime,"UMSW_Fields"))
for name in set(re.findall(r"uwData\w+\d+(?=\[i\])",runtime)):
    vm.eval("let "+name+"=[0,0,0];")
start=hud.index("DialogCreate(1,1")
install(vm,"void draw(int i,int dx){"+hud[start:hud.index("Wait(1.0",start)])
vm.eval("""
let gt_Show=null,auto_Update_Trigger=null,auto_Update_target=0;
let gv_window=[0,0,0],labels=[],uwOwner=[0,1,2],c_maxPlayers=4;
let c_playerTypeUser=1,c_playerStatusActive=1,c_triggerControlTypeImage=7,c_triggerControlTypeLabel=4;
let libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
function PlayerType(p){return p===2?1:0}
function PlayerStatus(){return 1}
function UMSX_BankKeyExists(a,b,k){return bank.has(k.replace(/^(NameT|C)/,""))}
function UMS_LoadText(k){return bank.get(k)}
function UMS_LoadColor(k){return bank.get(k)}
function UMS_LoadString(k){return bank.get(k)}
let original=libNtve_gf_CreateDialogItemImage,widget=UMSL_Widget,reads=0;
let name="",shade=0,kind=new Map(),values=new Map();
function PlayerName(p){reads++;return name}
function PlayerGetColorIndex(p,x){reads++;return shade}
function libNtve_gf_ConvertPlayerColorToColor(n){return n}
function DialogControlGetType(id){if(!pictures.has(id))throw Error("stale handle");return kind.get(id)}
function libNtve_gf_CreateDialogItemLabel(p,w,h,a,x,y,value){
    const id=original(p),k="UMS.ui."+id+".2Prop";
    kind.set(id,4);values.set(id,value);table.set(k,16);table.set(k+"16",value);return id;
}
libNtve_gf_CreateDialogItemImage=(p,w,h,a,x,y,t,f,mode,tiled,color)=>{
    const id=original(p);kind.set(id,7);values.set(id,color);table.set("UMS.ui."+id+".2C",color);return id;
};
UMSL_Widget=(k,id,p,control,writing)=>{
    widget(k,id,p,control,writing);
    if(!control||!writing)return;
    const prefix=k+"u2";
    bank.set(prefix+"Type",kind.get(id)+1);
    if(kind.get(id)===4){
        bank.set(prefix+"Prop",16);bank.set(prefix+"Prop16",values.get(id));
    }else{
        bank.set(prefix+"HasC",true);bank.set(prefix+"C",values.get(id));
    }
};
""")
vm.eval("""
for(let i=0;i<100;i++){
    bank.clear();reads=0;name=i%2?"score "+i:"";shade=i;
    draw(1,0);
    const old=labels[1];
    if(reads!==2)throw Error("repeated input");
    UMS_AutoRefresh();UMS_AutoSave();
    const labelKey=UMSW_Key(old);
    const imageKey=UMSW_Key(lastPicture);
    if(!UMSL48_HasCaption(labelKey)||!UMSL48_HasTint(imageKey))throw Error("missing inputs");
    uwDatacontrol1[1]=old;
    uwDatacontrol2[2]=old;
    transfer(1,"child",true);transfer(2,"parent",true);
    if(bank.get("childcontrol1")!==labelKey || bank.get("parentcontrol2")!==labelKey)
        throw Error("stored transient ID");
    if(!UMSW48_ValidControl("childcontrol1") || !UMSW48_ValidControl("parentcontrol1"))throw Error("rejected good frame");
    bank.delete(labelKey+"UILive");
    if(UMSW48_ValidControl("childcontrol1") || errors.pop()[0]!=="UMS.Block")throw Error("missing presence accepted");
    bank.set(labelKey+"UILive",true);
    if(UMSW48_ValidControl("absent") || errors.pop()[0]!=="UMS.Block")throw Error("missing frame accepted");
    Drop(1);name="future";shade=-1;
    UMS_AutoPrepareFields();UMS_AutoRefresh();
    transfer(1,"child",false);transfer(2,"parent",false);
    const fresh=UMSW_Button(labelKey);
    if(uwDatacontrol1[1]!==fresh || uwDatacontrol2[2]!==fresh || fresh===old || UMSW_Key(old)!=="?")
        throw Error("stale worker or local array");
    if(values.get(fresh)!==(i%2?"score "+i:"")||values.get(UMSW_Button(imageKey))!==i||reads!==2)
        throw Error("input recomputed");
    if(!pictures.has(uwDatacontrol1[1]))throw Error("callback target missing");
    values.set(uwDatacontrol1[1],"done");
    if(values.get(uwDatacontrol2[2])!=="done")throw Error("alias mismatch");
    bank.delete(labelKey+"u2Prop16");bank.delete(imageKey+"u2C");
    if(UMSL48_HasCaption(labelKey)||UMSL48_HasTint(imageKey))throw Error("accepted damaged payload");
    Drop(1);
}
if(errors.length)throw Error(JSON.stringify(errors[0]))
""")
print("PASS indexed local array and private worker share a fresh ID x100, typed label, tint and missing inputs")

# Borrowed fields share one updater. The index vector includes both a
# member array and a matrix whose second coordinate is a constant.
shared = source[:source.index("bool gt_Show_Func")]+"""
struct View {
    int[3] icons;
};
View gv_view;
int[3][2] gv_matrix;
void Populate(int i){
    DialogCreate(1,1,c_anchorCenter,0,0,true);
    gv_window[i]=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),30,10,c_anchorCenter,0,0,StringToText(""),Color(100,100,100),false,0.0);
    gv_view.icons[i]=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),30,10,c_anchorCenter,0,0,StringToText(""),Color(100,100,100),false,0.0);
    gv_matrix[i][1]=DialogControlLastCreated();
    Update(gv_view.icons[i]);
    Update(gv_matrix[i][1]);
}
void Drop(int i){DialogDestroy(gv_window[i]);}
"""
state,root,files=scan(shared)
assert state.borrowed_controls=={"gv_view.icons[]","gv_matrix[][]"},state.borrowed_controls
assert state.control_locals=={"auto_Update_TriggerFunc":{"target"}}
program=next(iter(files.values()))
assert not index(program)["errors"]
assert 'IntToString(i)+"_"+IntToString(1),true,UMSL47_DialogControlLastCreated()' in program
_,runtime,wait_report=expand_waits(root,"",local_files=files,control_locals=state.control_locals)
code,report=generate("",[],[],expanded=True,scripts=state,index_controls=True)
assert report.count("BorrowedControl48")==2, str([r for r in report.splitlines() if "gv_view" in r or "gv_matrix" in r])[:490]
rows=(report+"\n"+wait_report).splitlines()
counts={}
verify(runtime+code,inventory=counts,startup=rows)
assert counts["waitControls"]==1 and counts["clickBindings"]==2
assert report.count("BorrowedSlot48")==2
for path in ("gv_view.icons[i0]", "gv_matrix[i0][i1]"):
    assert code.count(f"UMSL47_Owns(k,true,{path})") == 3
verify_claims([program],{},rows)
for broken in (program.replace("IntToString(1)", "IntToString(i)"),
               program.replace("gv_matrix[i][1]=UMSL47_Claim","gv_matrix[i][0]=UMSL47_Claim")):
    try:
        verify_claims([broken],{},rows)
    except ValueError:
        continue
    raise AssertionError("incorrect matrix ownership claim")
for edited in (shared+"void Extra(){Update(5);}",
               shared.replace("gv_matrix[i][1]=","gv_matrix[i+1][1]="),
               shared.replace("Update(gv_matrix", "gv_matrix[i][1]=42;Update(gv_matrix")):
    assert not scan(edited)[0].borrowed_controls
print("PASS shared worker accepts verified matrix and record indices, rejects unrelated numbers and writes")

# These handles belong to surviving map-created controls. Rebind the
# delayed updater after the map creates fresh controls in a new session.
vm=widget_vm(code)
install(vm,program[:program.index("int[3] gv_window")]+program[program.index("void Populate"):])
install(vm,"void refresh() "+body(code,"UMS_AutoRefresh"))
install(vm,"void transfer(int i,string key,bool save) "+body(runtime,"UMSW_Fields"))
vm.eval("let uwButtonIds=[],uwButtonKeys=[],uwButtonCount=0;")
install(vm,ctrl[ctrl.index("void UMSW_ResetButtons"):].replace("string UMSW_Key","void UMSW_Key"))
vm.eval("""
let gt_Show=null,auto_Update_Trigger=null,gv_window=[0,0,0],gv_view={icons:[0,0,0]},gv_matrix=[[0,0],[0,0],[0,0]];
let uwOwner=[0,1,1],uwDatacontrol1=[0,0,0];
function UMS_LoadString(k){return bank.get(k)}
function Update(id){}
function libNtve_gf_CreateDialogItemLabel(id){return libNtve_gf_CreateDialogItemImage(id)}
for(let i=0;i<100;i++){
    bank.clear();Populate(1);Populate(2);refresh();
    const a=gv_view.icons[2],b=gv_matrix[1][1];
    uwDatacontrol1[1]=a;uwDatacontrol1[2]=b;
    transfer(1,"record",true);transfer(2,"matrix",true);
    Drop(1);Drop(2);refresh();
    if(UMSW_Key(a)!=="?"||UMSW_Key(b)!=="?")throw Error("stale worker target");
    Populate(2);Populate(1);refresh();
    transfer(1,"record",false);transfer(2,"matrix",false);
    if(uwDatacontrol1[1]!==gv_view.icons[2]||uwDatacontrol1[2]!==gv_matrix[1][1]||
       uwDatacontrol1[1]===a||uwDatacontrol1[2]===b)throw Error("worker crossed slots");
    Drop(2);Drop(1);
}
if(errors.length)throw Error(JSON.stringify(errors[0]))
""")
print("PASS shared updater x100 across two simultaneous controls, reversed creation order and retired slots")

# A worker may retain an element of a bounded window construction loop.
# The reconstructed cell must publish the same key as the first allocation.
bounded = shared[:shared.index("void Populate")] + """
int gv_parent;
void Draw(){
    int i;
    DialogCreate(200,150,c_anchorCenter,0,0,true);
    gv_parent=DialogLastCreated();
    i=1;
    for(;i<=2;i+=1){
        libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),30,10,c_anchorCenter,i*5,0,StringToText(""),Color(100,100,100),false,0.0);
        gv_view.icons[i]=DialogControlLastCreated();
    }
}
void Dispatch(int i){ Update(gv_view.icons[i]); }
void Drop(){ DialogDestroy(gv_parent); }
"""
state,root,files=scan(bounded)
assert "gv_parent" in state.scalar_widgets, state.scalar_widgets
assert "gv_view.icons[]" in state.borrowed_controls
assert state.control_locals=={"auto_Update_TriggerFunc":{"target"}}
from ums_scenario.presentation import binding_key
key=binding_key("gv_view.icons[i0]", "Control")
claim=f'UMSL47_Claim("{key}"+"_"+IntToString(i),true,UMSL47_DialogControlLastCreated())'
assert state.scalar_widgets["gv_parent"][1].count(claim)==1
assert next(iter(files.values())).count(claim)==1
for bad in (bounded+"void Escape(){Unknown(gv_view.icons[1]);}",
            bounded.replace("i<=2","i<=3")):
    assert "gv_parent" not in scan(bad)[0].scalar_widgets
print("PASS bounded replay and suspended borrower use identical cell keys")
program=next(iter(files.values()))
_,runtime,wait_report=expand_waits(root,"",local_files=files,control_locals=state.control_locals)
code,report=generate("",[],[],expanded=True,scripts=state,index_controls=True)
rows=(report+"\n"+wait_report).splitlines()
assert "BorrowedReplay49\tControl\tgv_view.icons[i0]\tgv_parent" in rows
verify(runtime+code,inventory={},startup=rows)
verify_claims([program, code],{},rows)
for damaged in ([program], [code], [program,code.replace(claim,"0")],
                [program.replace(claim,"0"),code], [program,code.replace("IntToString(i)","IntToString(1)")]):
    try:
        verify_claims(damaged,{},rows)
    except ValueError:
        continue
    raise AssertionError("missing or corrupted bounded replay claim")

# Exercise the generated rollback branch independently of the original
# allocation. Reuse an ID owned by a different parent on alternating loads.
import quickjs
from ums_scenario.compiler.widget_slots import WidgetSlot
slot=WidgetSlot("Control",borrowed=True,replay_parent="parent")
body=slot.guard("restore(child);","child",False)
assert "Missing borrowed child " in code and "WasZero49" in code
ctx=quickjs.Context()
ctx.eval("""
let k="cell",parent=10,child=0,live=false,zero=false,actual=10,removed=0,restored=0,err="";
const c_invalidDialogControlId=-1;
function UMS_LoadBool(key){ return key===k+"UILive"?live:zero; }
function UMSL48_OwnsChild(key,c,p){return c>0 && actual===p;}
function UMSL47_ForgetControl(c){if(c!==child)throw Error();}
function UMSL47_DialogControlDestroy(c){removed++;}
function DataTableSetString(scope,key,value){err=value;}
function restore(c){restored++;}
function load(){"""+body+"""}
for(let i=0;i<100;i++){
    zero=i%2===0; actual=zero?10:20; child=i+1; live=false;
    load(); load();
    if(child!==(zero?0:-1)||err)throw Error("absent slot");
    live=true; actual=10; child=i+2; load();
}
if(removed!==50||restored!==100||err)throw Error("repeated retirement");
actual=20; load();
if(!err||restored!==100)throw Error("unowned restore");
""")
print("PASS bounded replay retires only owned future cells and preserves zero x100")

assert "Supported\tControl\tgv_view.icons[i0]\t" in report
assert "LoopRepair50\tControl\tgv_view.icons[i0]\tgv_parent\t1\t3" in rows
for bad in ("WasZero49", "Missing borrowed child ", "UMSL47_DialogControlDestroy(gv_view.icons[i0])"):
    try:
        verify(runtime+code.replace(bad,"altered"),inventory={},startup=rows)
    except ValueError as exc:
        assert "replay transfer" in str(exc), exc
    else:
        raise AssertionError(bad)

from check_scalar_widgets import scalar_widgets
scalars = scalar_widgets(rows)
assert scalars
verify(runtime+code,inventory={},startup=rows,scalars=scalars)
for receipt in ("BorrowedReplay49", "BorrowedControl48", "OwnedPosition", "RegisteredControl49"):
    missing = [line for line in rows if not line.startswith(receipt+"\t")]
    try:
        verify(runtime+code,inventory={},startup=missing,scalars=scalars)
    except ValueError:
        continue
    raise AssertionError("accepted missing worker evidence "+receipt)

wrong_order = code.replace("while (i0<3) {\n        if (UMS_LoadInt(", "while (i0<2) {\n        if (UMS_LoadInt(")
assert wrong_order != code
try:
    verify(runtime+wrong_order,inventory={},startup=rows,scalars=scalars)
except ValueError as exc:
    assert "borrowed replay transfer" in str(exc), exc
else:
    raise AssertionError("accepted incomplete parent scan")

# Exercise the generated preparation loop, including stale ID reuse.
prepare = code.split("void UMS_AutoPrepareFields() {",1)[1].split("UMSL47_LinkEnd(false);",1)[0]
parent_key = binding_key("gv_parent", "Dialog")
ctx = quickjs.Context()
ctx.eval("""
let gv_view={icons:[0,0,0]}, gv_parent=0, builds=0, removed=0, links={}, restored={};
const IntToString=String,c_invalidDialogControlId=-1;
function UMSL47_LinkBegin(){links={};restored={};}
function UMS_LoadInt(key){return key.endsWith("_0Slot47")?1:2;}
function UMS_LoadBool(key){return key.endsWith("WasZero49")||!key.endsWith("_0UILive");}
function UMSL47_DialogLive(v){return v>0&&v===builds;}
function UMSL47_ChildLive(v,p){return UMSL47_DialogLive(p)&&v>10*p&&v<=10*p+2;}
function UMSL47_ImageLive(v){return UMSL47_ChildLive(v,gv_parent);}
function UMSL47_Owns(k,c,v){return c?v===builds*10+Number(k.slice(-1))&&v>0:UMSL47_DialogLive(v);}
function UMSL48_OwnsChild(k,c,p){return UMSL47_Owns(k,true,c)&&UMSL47_ChildLive(c,p);}
function UMSL47_DialogDestroy(p){if(!UMSL47_DialogLive(p))throw Error("wrong owner");removed++;}
function UMSX_Scalar"""+parent_key+"""(){
    gv_parent=++builds;
    gv_view.icons=[0,10*builds+1,10*builds+2];
}
function UMSX_Key(k,unused,v){links[k]=v;}
function UMSL47_Widget(k,v,c,save){if(c)restored[k]=v;}
function DataTableSetString(scope,k,v){throw Error(v);}
function prepare(){"""+prepare.replace("string k;", "let k;").replace("int i0;", "let i0;")+"""}
for(let n=1;n<=100;n++){
    gv_view.icons[2]=n%2?0:gv_view.icons[1];
    prepare();prepare();
    if(builds!==n||removed!==n-1)throw Error("duplicate or missing replay");
    for(let i=1;i<=2;i++){
        let k='"""+key+"""_'+i;
        if(links[k]!==n*10+i||restored[k]!==links[k])throw Error("wrong worker slot");
    }
}
""")
print("PASS generated worker projection repairs stale cells and rebinds both links x100")

# A borrowed template cell must be repaired before the continuation
# resolves its saved reference. Reusing the outer axis for the column
# would redirect the event to another player's icon.
panel_worker = shared[:shared.index("struct View")] + """
int[3] gv_panels;
int[3][3] gv_matrix;
void Populate(int i){
    DialogCreate(1,1,c_anchorCenter,0,0,true);
    gv_window[i]=DialogLastCreated();
    DialogControlCreate(gv_window[i],c_triggerControlTypePanel);
    gv_panels[i]=DialogControlLastCreated();
    DialogControlCreateInPanelFromTemplate(gv_panels[i],c_triggerControlTypeLabel,"TriggerDialogFrame/TriggerControlLabelTemplate");
    gv_matrix[i][1]=DialogControlLastCreated();
    DialogControlCreateInPanelFromTemplate(gv_panels[i],c_triggerControlTypeLabel,"TriggerDialogFrame/TriggerControlLabelTemplate");
    gv_matrix[i][2]=DialogControlLastCreated();
    Update(gv_matrix[i][1]);
    Update(gv_matrix[i][2]);
}
void Drop(int i){DialogDestroy(gv_window[i]);}
"""
state,root,files=scan(panel_worker)
assert state.borrowed_controls=={"gv_matrix[][]"},state.borrowed_controls
_,runtime,wait_report=expand_waits(root,"",local_files=files,control_locals=state.control_locals)
code,report=generate("",[],[],expanded=True,scripts=state,index_controls=True)
assert "PanelRepair49" in report, state.panel_templates
counts={}
verify(runtime+code,inventory=counts,startup=(report+"\n"+wait_report).splitlines())
assert counts["panelRepairs"]==counts["waitControls"]==counts["clickBindings"]==1
print("PASS borrowed template cells retain their worker index across repair")
