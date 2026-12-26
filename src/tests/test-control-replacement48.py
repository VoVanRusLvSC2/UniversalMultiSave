"""An indexed menu may replace an older button in exactly the same slot."""
from widget_vm48 import install_dialog_registry, install_slot_checks, widget_vm, install
from ums_scenario.fields import generate
from ums_scenario.templates import galaxy
from ums_scenario.frontend.recovery_ast import index


guard = galaxy("RetainDialogControl")
button = """
    libNtve_gf_CreateDialogItemButton(gv_box[i],80,40,c_anchorTop,0,0,StringToText(""),StringToText("Next"),"");
    gv_next[i]=DialogControlLastCreated();
"""
hide = "UMSL47_HideDialogControl(gv_next[i]);"
source = guard + """
int[5] gv_box;
int[5] gv_next;
void Init(int i){
    DialogCreate(250,300,c_anchorCenter,0,0,false);
    gv_box[i]=DialogLastCreated();
""" + button + """
}
void Update(int i,int j){
    @hide
    @button
    DialogControlSetEnabled(gv_next[i],PlayerGroupSingle(i),false);
}
"""
source = source.replace("@hide",hide).replace("@button",button.replace("Next","Back"))


def route(text):
    result, report = generate(text, [], [], expanded=True)
    assert not index(result)["errors"]
    return "LiveControl48\tControl\tgv_next[i0]\tgv_box[i0]\tc_triggerControlTypeButton" in report


assert route(source)
assert route(source.replace("UMSL47_HideDialogControl", "Retire"))
title = 'DialogSetTitle(gv_box[i],StringExternal("Title"));'
titled = source.replace(
    "gv_next[i]=DialogControlLastCreated();", "gv_next[i]=DialogControlLastCreated();"+title, 1)
assert route(titled)
assert not route(titled.replace('StringExternal("Title")','Read(DialogControlLastCreated())'))
assert not route(titled+"text StringExternal(string key){return GetTitle();}")
assert route(source.replace(hide,hide+"UMSL47_HideDialogControl(gv_other[i]);"))
for invalid in [
    source.replace(hide,""),
    source.replace("gv_next[i]=", "gv_next[9]=", 1),
    source.replace("gv_next[i]=", "gv_next[Index()]=", 1),
    source.replace(hide,hide.replace("[i]","[j]")),
    source.replace(hide,hide+"i+=1;"),
    source.replace(hide,hide+"Wait(0.5,c_timeGame);"),
    source.replace(hide,hide+"SaveAlias(gv_next[i]);"),
    source.replace("PlayerGroupAll(),false", "PlayerGroupAll(),true"),
    source.replace("DialogControlSetVisible(", "DialogSetVisible("),
    source.replace("DialogControlSetVisible(", "SaveAlias(handleId);DialogControlSetVisible("),
    source.replace(hide,hide+"DialogControlDestroy(gv_next[i]);"),
    source.replace("void Update","int gv_alias; void Update").replace(hide,"gv_alias=gv_next[i];"+hide),
]:
    assert not route(invalid), invalid
print("PASS repeated indexed button requires a proven hide on the exact slot and no alias")

# Materialize the generated passes. The old ID is still alive and hidden.
# Reapplying the checkpoint must only target the replacement under that
# player's window, without invoking the original action again.
script, _ = generate(source, [], [], expanded=True)
vm = widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
install_dialog_registry(vm)
install_slot_checks(vm)
vm.eval("""
let gv_box=[0,12,23,0,0],gv_next=[0,42,45,0,0];
const c_triggerControlTypeButton=2, c_invalidDialogControlId=0;
const props=new Map(),written=[];
function DialogControlGetType(id){if(!pictures.has(id))throw Error("dead handle");return 2}
function UMS_RegisterControl(key,id){UMSX_Key(key,0,id)}
function UMSX_DialogControlCreate(panel,type){
 if(!engine.has(panel)||type!==2)throw Error("wrong factory");
 pictures.set(++seq,panel);return seq;
}
function UMS_LoadString(k){return bank.get(k)}
function UMSX_Control(key,id,save){
 if(save)bank.set(key+"Seats48",1);
 if(save)bank.set(key,props.get(id));
 else {written.push(id);props.set(id,bank.get(key))}
}
function check(v){if(!v)throw Error("page restore "+JSON.stringify(errors))}
""")
for fn in ("UMSF48_SaveRaw","UMSF48_CheckRaw","UMSF48_PrepareRaw","UMSF48_LiveOwner",
           "UMS_AutoSave","UMS_AutoPrepareFields","UMS_AutoCheckFields"):
    start=script.rfind("\n",0,script.index(" "+fn+"("))+1
    install(vm,script[start:script.index("\n}",start)+2])
vm.eval("""
engine.add(12);engine.add(23);
pictures.set(42,12);pictures.set(45,23);
reverse.set("a",42);reverse.set("b",45);
props.set(42,"Next");props.set(45,"Back");
UMS_AutoSave();captureWindows();
props.set(42,"Hidden");props.set(45,"Hidden");
for(let cycle=0;cycle<100;cycle++){
 const a=200+2*cycle,b=a+1;
 gv_next[1]=a;gv_next[2]=b;
 pictures.set(a,12);pictures.set(b,23);
 props.set(a,"Future");props.set(b,"Future");
 written.length=0;
 check(UMS_AutoCheckFields(false,true));
 UMS_AutoPrepareFields();
 check(written.join(",")===[a,b].join(","));
 check(props.get(a)==="Next" && props.get(b)==="Back");
 check(props.get(42)==="Hidden" && props.get(45)==="Hidden");
 check(!errors.length && seq===0);
}
""")
print("PASS repeated menu rollback x100 writes only current IDs and leaves retired buttons hidden")
