"""Cross-slot button updates can displace an older, still-visible control."""
from widget_vm48 import install_dialog_registry, widget_vm, install, install_layout
from ums_scenario.compiler.displaced import Handoffs
from ums_scenario.templates import galaxy
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index, verify_worker

button = """
    libNtve_gf_CreateDialogItemButton(gv_box[i],80,40,c_anchorTop,0,0,StringToText(""),StringToText("Next"),"");
    gv_next[i]=DialogControlLastCreated();
"""
source = galaxy("RetainDialogControl") + """
// 🌐 Competing actions assign the same cell.
int[5] gv_box;
int[5] gv_next;
int[5] gv_other;
void Init(int i){
    DialogCreate(250,300,c_anchorCenter,0,0,false);
    gv_box[i]=DialogLastCreated();
""" + button + """
}
void Update(int i){
    UMSL47_HideDialogControl(gv_next[i]);
""" + button + """
}
void Click(int i){
    if (EventPlayer()==i && EventDialogControl()==gv_next[i]) {
        GrantReward();
    }
}
void Forward(int i){
    UMSL47_HideDialogControl(gv_other[i]);
""" + button + """
}
"""
plan = Handoffs(source)
code, report = generate(source, [], [], expanded=True, handoffs=plan)
assert plan.counts == {"gv_next[i0]": 3}, report
before = plan.edits.copy()
assert not plan.bind("gv_next[i0]", [["i"]] * 3, "gv_box[i0]") and plan.edits == before
instrumented = plan.apply()
assert instrumented.count("gv_next[i]=UMSF48_Handoff(") == 3
assert instrumented.count("DialogControlLastCreated()") == 3
assert not index(instrumented)["errors"]
verify_worker(code)
assert "Displaced48" in report
print("PASS displaced button hooks and generated restore phases")

for target, expected in (("c_invalidDialogControlId", True), ("gv_next[1]", False)):
    with_event = source + """
void Bind(trigger t){
    TriggerAddEventDialogControl(t, c_playerAny, """ + target + """, c_triggerControlEventTypeClick);
}
"""
    subscribed = Handoffs(with_event)
    _, event_report = generate(with_event, [], [], expanded=True, handoffs=subscribed)
    assert ("Displaced48" in event_report) == expected
    assert bool(subscribed.edits) == expected
print("PASS direct handle listeners require an independent rebind proof")

from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners


def audit(text):
    stream = list(tokens(text))
    return verify_live_owners(stream, pairs(stream), report.splitlines())


packed = instrumented + "\n" + code
assert audit(packed)

# Expanded moves some or all of these writes to separate workers.
for split in ("void Forward", "void Init"):
    at = source.index(split)
    divided = Handoffs(source[:at], source[at:])
    _, rows = generate(source, [], [], expanded=True, handoffs=divided)
    assert rows == report
    assert divided.apply() + divided.workers() == instrumented
    assert audit(divided.apply() + divided.workers() + "\n" + code)
print("PASS assignments split between map and workers or entirely in workers")

factory = "libNtve_gf_CreateDialogItemButton"
routed = source.replace(factory, "UMSX_" + factory)
workers = Handoffs("", routed)
_, routed_report = generate(source, [], [], expanded=True, handoffs=workers)
assert routed_report == report
assert workers.apply() + workers.workers() == instrumented.replace(factory, "UMSX_" + factory)
for invalid in ("gv_other[i]", "gv_box[j]", "gv_box[i+1]"):
    altered = Handoffs("", routed.replace("(gv_box[i],80", "(" + invalid + ",80", 1))
    _, altered_report = generate(source, [], [], expanded=True, handoffs=altered)
    assert "Displaced48" not in altered_report and not altered.edits
print("PASS routed constructors require the same parent and index on every write")
assert audit(workers.apply() + workers.workers() + "\n" + code)
for a,b in [
        ("DialogControlLastCreated()", "DialogControl LastCreated()"),
        ("(gv_box[i],80", "(gv_box[i],80,0"),
        ("UMSF48_CheckPreviousLayout(k);", 'k=""; UMSF48_CheckPreviousLayout(k);'),
        ("(gv_box[i],80", "(gv_other[i],80"),
        ("(gv_box[i],80", "(gv_box[j],80"),
        ("gv_next[i]=UMSF48_Handoff(", "gv_next[i]=Other("),
        ("gv_next[i],DialogControlLastCreated()", "gv_next[j],DialogControlLastCreated()"),
        ("UMSF48_CheckPreviousLayout(k)", "Other(k)"),
        ("UMSF48_DisplacedIO(k,gv_box[i0]", "UMSF48_DisplacedIO(k,gv_box[1]")]:
    assert a in packed
    try:
        audit(packed.replace(a,b,1))
    except ValueError as exc:
        assert "displaced" in str(exc)
    else:
        raise AssertionError(a)
print("PASS packed hook inventory rejects missing, shifted or misrouted history")

vm = widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
install_dialog_registry(vm)
vm.eval("""
let gv_box=[0,12,0,0,0],gv_next=[0,0,0,0,0];
const c_triggerControlTypeButton=2, c_invalidDialogControlId=0;
const c_maxPlayers=3,c_playerTypeUser=1,c_playerStatusActive=1;
const PlayerType=()=>1,PlayerStatus=()=>1;
const props=new Map();
function UMSX_UIFlags(id,p){return props.get(id).shown===p ? 15 : 14}
function DialogControlGetType(id){if(!pictures.has(id))throw Error("dead handle");return 2}
function UMS_RegisterControl(key,id){UMSX_Key(key,0,id)}
function UMSX_DialogControlCreate(panel,type){
 if(!engine.has(panel)||type!==2)throw Error("wrong factory");
 pictures.set(++seq,panel);return seq;
}
function UMS_LoadString(k){return bank.get(k)}
function UMSX_Control(key,id,save){
 if(save)bank.set(key,props.get(id));
 else props.set(id,bank.get(key));
}
function check(v){if(!v)throw Error("displaced menu "+JSON.stringify(errors))}
function UMSX_StockPosition47(id){check(pictures.has(id))}
function UMSX_CheckStock47(k,id){check(bank.get(k)===props.get(id))}
function libNtve_gf_CreateDialogItemButton(parent){
 lastPicture=UMSX_DialogControlCreate(parent,2);
 props.set(lastPicture,{shown:2,caption:"A"});
}
function PlayerGroupAll(){return [1,2]}
function DialogControlSetVisible(id,pg,value){props.set(id,{shown:0,caption:"hidden"})}
const c_anchorTop=1;
let gv_other=[0,0,0,0,0];
let seat=1,target=0;
function EventPlayer(){return seat}
function EventDialogControl(){return target}
function clicks(previous){
 const paid=grants;
 target=previous;Click(1);
 seat=2;target=gv_next[1];Click(1);
 check(grants===paid);
 seat=1;Click(1);
 check(grants===paid+1);
}
""")
for fn in ("UMSF48_SaveRaw","UMSF48_CheckRaw","UMSF48_PrepareRaw","UMSF48_LiveOwner",
           "UMS_AutoSave","UMS_AutoPrepareFields","UMS_AutoCheckFields"):
    start=code.rfind("\n",0,code.index(" "+fn+"("))+1
    install(vm,code[start:code.index("\n}",start)+2])
# Use the actual bidirectional alias registry and layout writer. A sibling
# can refer to an older visible button even after the map variable changed.
install_layout(vm)
vm.eval("""
let uxUnknown=0, uxSkipped=0, relativeParent=0;
function DataTableGetString(_,k){return table.get(k)||""}
function DataTableSetString(_,k,v){
 if(k==="UMS.Block"||k==="UMS.VerifyError") errors.push([k,v]); else table.set(k,v);
}
const PlayerGroupSingle=p=>p;
function UMSX_LayoutKey(id,p){return "layout."+id+"."+p}
function UMSX_DialogControlSetPositionRelative(id,pg,anchor,parent){relativeParent=parent}
""")
install(vm,galaxy("ForgetControl"))
install(vm,galaxy("DisplacedControls48"))
install(vm,galaxy("RetainDialogControl"))
install(vm,instrumented[instrumented.index("void Update"):])
vm.eval("""
engine.add(12);Update(1);const hidden=gv_next[1];Update(1);
const old=gv_next[1];
UMSX_Key("original",0,old);
UMS_AutoSave();captureWindows();
const earlier=new Map(bank);
bank.clear();
Forward(1);
UMSX_Key("original",old,gv_next[1]);
clicks(old);
props.set(gv_next[1],{shown:1,caption:"B"});
UMS_AutoSave();captureWindows();
const key=[...bank.keys()].find(k=>k.endsWith("Old48") && bank.get(k)===2).slice(0,-5);
check(props.get(hidden).shown===0 && props.get(old).shown===2);
const layout=UMSX_LayoutKey(gv_next[1],1);
table.set(layout,"0 1 2 3");table.set(layout+"P",old);
UMSX_Layout("placement",gv_next[1],1,true);
check(!uxUnknown && bank.get("placementrel")===key+"Old.1");
for(let n=0;n<100;n++){
 Forward(1);Forward(1);
 check(table.has("UMS.key."+key+"Old.2") && table.has("UMS.key."+key+"Old.3"));
 check(UMSF48_DisplacedCount(key)===3 && UMS_AutoCheckFields(false,true));
 UMS_AutoPrepareFields();UMS_AutoPrepareFields();
 check(UMSF48_DisplacedCount(key)===1 && pictures.size===3);
 check(props.get(gv_next[1]).caption==="B" && props.get(old).caption==="A");
 check(!table.has("UMS.key."+key+"Old.2") && !table.has("UMS.key."+key+"Old.3"));
 clicks(old);
 check(releases===2*(n+1) && errors.length===0);
}
pictures.clear();table.clear();props.clear();gv_next[1]=0;
gv_box[1]=99;engine.add(99);
check(UMS_AutoCheckFields(false,true));
UMS_AutoPrepareFields();
const recovered=table.get("UMS48.old."+key+".1");
check(pictures.size===2 && pictures.get(recovered)===99);
check(props.get(recovered).shown===2 && props.get(gv_next[1]).shown===1);
UMSX_Layout("placement",gv_next[1],1,false);
check(!uxSkipped && relativeParent===recovered && recovered!==old);
clicks(recovered);
check(grants===102);
UMSF48_CheckPreviousLayout(key);
const later=new Map(bank);
function selectSnapshot(snapshot){
 bank.clear();
 for(const [k,v] of snapshot)bank.set(k,v);
 check(UMS_AutoCheckFields(false,true));
 UMS_AutoPrepareFields();
}
selectSnapshot(earlier);
check(pictures.size===1 && !table.has("UMS.key."+key+"Old.1"));
check(!table.has("UMS.id."+recovered) && !pictures.has(recovered));
check(props.get(gv_next[1]).caption==="A");
selectSnapshot(later);
const returned=table.get("UMS48.old."+key+".1");
check(returned!==recovered && pictures.size===2);
UMSX_Layout("placement",gv_next[1],1,false);
check(!uxSkipped && relativeParent===returned);
clicks(returned);
bank.delete(key+"Old.1Raw48");
check(!UMS_AutoCheckFields(false,true) && errors.pop()[0]==="UMS.Block" && pictures.size===2);
// Another factory reuses the same number in the same window and with
// the same type. The retired alias, not a kind check, distinguishes it.
UMSL47_ForgetControl(returned);
UMSX_Key("foreign",0,returned);
const foreign={shown:2,caption:"unrelated"};
props.set(returned,foreign);
selectSnapshot(later);
const replacement=table.get("UMS48.old."+key+".1");
check(replacement!==returned && props.get(returned)===foreign);
check(props.get(replacement).caption==="A" && pictures.size===3);
check(table.get("UMS.key.foreign")===returned);
clicks(replacement);
UMSL47_ForgetControl(replacement);
pictures.delete(replacement);
bank.clear();
UMS_AutoSave();captureWindows();
check(bank.get(key+"Old.1Raw48")===1);
const vacant=new Map(bank);
selectSnapshot(later);
check(pictures.size===3);
selectSnapshot(vacant);
check(pictures.size===2 && props.get(returned)===foreign);
UMSF48_CheckPreviousLayout(key);
selectSnapshot(earlier);
check(pictures.size===2 && table.get("UMS.key.foreign")===returned);
// Keep an older hole and a visible later sibling in the same window.
// The sibling must retain its original index, including after a fresh load.
selectSnapshot(later);
const firstId=table.get("UMS48.old."+key+".1");
Forward(1);
const secondId=table.get("UMS48.old."+key+".2");
check(firstId && secondId && firstId!==secondId);
UMSL47_ForgetControl(firstId);
pictures.delete(firstId);
bank.clear();
UMS_AutoSave();captureWindows();
check(bank.get(key+"Old.1Raw48")===1 && bank.get(key+"Old.2Raw48")===4);
const sparse=new Map(bank);
selectSnapshot(earlier);
selectSnapshot(sparse);
check(!table.has("UMS.key."+key+"Old.1"));
const peer=table.get("UMS.key."+key+"Old.2");
check(peer>0 && peer!==secondId && props.get(peer).caption==="B");
UMSF48_CheckPreviousLayout(key);
check(!errors.length && props.get(returned)===foreign);
table.set("UMS.key."+key+"Old.2",returned);
check(!UMS_AutoCheckFields(false,true) && errors.pop()[0]==="UMS.Block");
check(!UMSF48_DisplacedIO(key,99,2,false) && errors.pop()[0]==="UMS.VerifyError");
check(props.get(returned)===foreign && pictures.has(peer));
""")
print("PASS same-kind ID reuse, sparse displaced siblings and conflicting alias rejection")
print("PASS displaced control x100, visible only to second seat, hidden predecessor, fresh session, relative layout, click identity and corruption")
