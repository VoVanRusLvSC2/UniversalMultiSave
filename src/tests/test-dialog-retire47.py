"""Execute generated dialog creation and retirement at both checkpoint boundaries."""
import re
import quickjs

from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import dialog_families, generate
from ums_scenario.presentation import binding_key

source = """int gv_dialog; int gv_shop; int gv_next;
void Open() {
DialogCreate(100,50,c_anchorCenter,0,0,true);
gv_dialog=DialogLastCreated();
DialogControlCreate(gv_dialog,c_triggerControlTypeButton);
gv_shop=DialogControlLastCreated();
DialogControlCreate(gv_dialog,c_triggerControlTypeButton);
gv_next=DialogControlLastCreated();
Reward();
}"""
assert dialog_families(source)[2] == {"gv_dialog":["gv_shop","gv_next"]}
implicit=source.replace("DialogControlCreate(gv_dialog,", "DialogControlCreate(DialogLastCreated(),")
assert dialog_families(implicit)[2]==dialog_families(source)[2]
assert dialog_families(implicit+"bool Check(){return gv_shop==gv_shop;}")[2]
assert not dialog_families(implicit+"bool Check(){return gv_shop==foreign;}")[2]
assert not dialog_families(implicit.replace("gv_shop=DialogControlLastCreated();",
    "gv_shop=DialogControlLastCreated(); Wait(0.0,c_timeGame);"))[2]
init = """
void InitGlobals(){gv_dialog=c_invalidDialogId;gv_shop=c_invalidDialogControlId;}
void InitMap(){InitGlobals();}
"""
assert dialog_families(source+init)[2]
for bad in [
    "int alias; void Copy(){alias=gv_dialog;}",
    "int alias; void Copy(){alias=gv_next;}",
    "void Reset(){gv_shop=c_invalidDialogControlId;}",
    "void Hidden(){Forward(gv_next);}",
    "void Destroy(){DialogDestroy(gv_dialog);}",
    "void Listen(){TriggerAddEventDialogControl(t,1,gv_shop,1);}",
    "void Attach(){DialogControlCreate(gv_dialog,1);}",
    init+"void Again(){InitGlobals();}",
    "int alias;void Click(){alias=EventDialogControl();}",
]:
    assert not dialog_families(source+bad)[2], bad
for getter in ["DialogLastCreated", "DialogControlLastCreated"]:
    alias = "int borrowed;"+source.replace("Reward();", "Reward();borrowed="+getter+"();")
    assert not dialog_families(alias)[2]
for ref in ("gv_shop","gv_dialog","gv_next","DialogLastCreated","DialogControlDestroy","EventDialogControl"):
    code,_=generate(source,[],[],expanded=True,scripts=ScriptState(include_names={ref}))
    assert "UMSX_Retire" not in code
print("PASS private dialog proof rejects aliases, late children, foreign consumers, repeated resets and event escapes")

code,report=generate(source,[],[],expanded=True)
assert "DialogLifetime" in report and "Reward" not in code
key=binding_key("gv_dialog","Dialog")
save,load=[line.strip() for line in code.splitlines() if 'k+"Life"' in line]
functions="\n".join(re.findall(r"^void UMSX_(?:Retire|UI)"+key+r"\(\) \{.*?^\}",code,re.M|re.S))
vm=quickjs.Context()
vm.eval("""
let k='panel', gv_dialog=0,gv_shop=0,gv_next=0;
let c_invalidDialogId=0,c_invalidDialogControlId=0,c_anchorCenter=0,c_triggerControlTypeButton=1;
let serial=3,dialog=0,last=0, foreign=false,deleted=0,problems=0,hidden=0;
let bank={},owners=new Map(),active=new Map();
function UMS_SaveInt(key,n){bank[key]=n;}
function UMS_SaveBool(key,n){bank[key]=n;}
function UMS_LoadInt(key){return bank[key]||0;}
function UMS_LoadBool(key){return !!bank[key];}
function DialogCreate(){return dialog=++serial;}
function DialogLastCreated(){return dialog;}
function DialogControlCreate(parent){last=++serial;owners.set(last,parent);return last;}
function DialogControlLastCreated(){return last;}
function DialogControlGetDialog(id){
    if(!owners.has(id))throw Error("stale control");
    return foreign && id===gv_next ? 999 : owners.get(id);
}
function UMS_RegisterControl(key,id){active.set(key,id);}
function UMS_RegisterDialog(key,id){active.set(key,id);}
function UMSL47_ForgetControl(id){if([...active.values()].includes(id))throw Error("not detached");}
function UMSX_DialogDestroy(id){
    if(!id || id!==dialog || [...active.values()].some(Boolean))throw Error("registry still bound");
    owners.clear();dialog=0;deleted++;
}
function DialogSetVisible(){hidden++;}
function PlayerGroupAll(){return [];}
function DataTableSetString(){problems++;}
""" + functions.replace("void ","function ") +
    "function save(){"+save+"} function load(){"+load+"}" +
    "function create(){UMSX_UI"+key+"();}" +
    "function register(){"+ "".join(
        'UMS_Register'+kind+'("'+binding_key(name,kind)+'",'+name+');'
        for name,kind in [("gv_dialog","Dialog"),("gv_shop","Control"),("gv_next","Control")]
    )+"}")
assert vm.eval("create();register();load();hidden===1 && deleted===0")
assert vm.eval("save();let live=bank;bank={};UMS_SaveInt(k+'Life',1);let absent=bank;foreign=true;load();problems===1 && active.size===3 && [...active.values()].every(Boolean)")
assert vm.eval("""
foreign=false;
for(let i=0;i<100;i++){
    bank=absent;load();load();
    if(gv_dialog||gv_shop||gv_next||deleted!==i+1)throw Error('future');
    save();
    bank=live;load();load();register();
    if(owners.size!==2||!owners.has(gv_shop)||!owners.has(gv_next))throw Error('missing');
    save();
}
problems===1 && deleted===100;
""")
print("PASS actual dialog retirement and recreation x100, unregister before destroy, legacy and foreign parent safety")

from ums_scenario.catalog.capabilities import effect
from ums_scenario.analysis.state_effects import evidence
for suffix in ("", "WithAnchor"):
    native="DialogSetPositionRelativeToUnit"+suffix
    assert effect(native)=="Mutation"
    row=evidence(native,effect(native),True,True)
    assert row["strategy"]=="observed" and row["verified"] is None
print("PASS attachment mutations have no unverifiable native readback claim")

# LastCreated remains stale if allocation fails. Do not query or mutate it.
assert vm.eval("""
let previousDialog=gv_dialog, previousShop=gv_shop, failures=problems, attempted=0;
let allocate=DialogCreate;
DialogCreate=()=>{attempted++;return 0;};
DialogLastCreated=()=>{throw Error("stale dialog");};
create();
gv_dialog===previousDialog && gv_shop===previousShop && problems===failures+1 && attempted===1
""")
assert vm.eval("""
DialogCreate=allocate;
DialogLastCreated=()=>dialog;
DialogControlCreate=()=>{attempted++;return -1;};
DialogControlLastCreated=()=>{throw Error("stale child");};
create();
gv_shop===previousShop && problems===failures+2 && attempted===2
""")
from ums_scenario.compiler.dialogs import guarded_recipe
direct=guarded_recipe("gv_shop=DialogControlCreate(gv_dialog,1); Next();","Shop")
vm.eval("function Next(){throw Error('setter on invalid ID');} function direct(){"+direct+"}")
assert vm.eval("direct(); gv_shop===-1 && attempted===3 && problems===failures+3")
print("PASS failed panel and control constructors never read stale handles or invoke later setters")

adapted=guarded_recipe("UMSX_libNtve_gf_CreateDialogItemButton(Panel()); Next();","Shop")
vm.eval("function Panel(){attempted++;return 9;} function UMSX_libNtve_gf_CreateDialogItemButton(p){return 0;} function adapted(){"+adapted+"}")
assert vm.eval("adapted(); attempted===4 && problems===failures+4")
print("PASS NativeLib adapter arguments evaluated once before constructor failure")
