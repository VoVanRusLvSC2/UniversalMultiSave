"""An author function can return both a window and its background via cursors."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.compiler.live_owners import resolve, raw_kinds

source = """
int[5] gv_window;
int[5][3] gv_item;
void CreateFrame(int size){
    DialogCreate(size,size,c_anchorCenter,0,0,true);
    DialogSetImageVisible(DialogLastCreated(),false);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
}
void Setup(){
    int p;
    int q;
    p=1;
    q=2;
    CreateFrame(250);
    gv_item[p][0]=DialogControlLastCreated();
    gv_window[p]=DialogLastCreated();
    DialogControlCreate(gv_window[p],c_triggerControlTypeButton);
}
"""
child = 'gv_item[i0][i1]'
parent = 'gv_window[i0]'
fields = {child:"Control", parent:"Dialog"}
dims = {child:[("i0",5),("i1",3)], parent:[("i0",5)]}

def routes(code):
    tree = index(code)
    assert not tree["errors"]
    owners = resolve(tree, fields, dims)
    return owners, dict(raw_kinds(tree, owners, dims))

assert routes(source) == ({child:parent},{child:"c_triggerControlTypeImage"}), routes(source)
assert routes(source.replace("[p][0]", "[q][p]"))[0] == {child:"gv_window[i1]"}
for old, new in (
    ("[p][0]", "[q][0]"),
    ("[p][0]", "[p][p]"),
    ("[p][0]", "[p][Next()]"),
    ("gv_window[p]=", "p+=1;gv_window[p]="),
    ("gv_window[p]=", "Wait(1,1);gv_window[p]="),
    ("gv_window[p]=", "gv_window[Next()]="),
    ("gv_item[p]", "Wait(0,1);gv_item[p]"),
    ("CreateFrame(250)", "CreateFrame(Other())"),
    ("DialogSetImageVisible", "Unknown"),
    ("DialogControlCreate(DialogLastCreated()", "DialogControlCreate(gv_window[1]"),
    ("DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);",
     "if(size>0){DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);}"),
    ("DialogCreate(size", "Wait(0,1);DialogCreate(size"),
    ("DialogCreate(size", "DialogCreate(Unknown()"),
):
    assert old in source
    assert not routes(source.replace(old,new))[0], new
print("PASS paired builder cursors, projected indices and ambiguous publication barriers")

# Classify constructor effects at the native child call. Keep downstream
# changes and unsupported animation modes in the child's own effect set.
changed = source + "void Hide(){DialogControlSetVisible(gv_item[1][0],PlayerGroupAll(),false);}"
effects = index(changed)["widgets"]["controlEffects"]
assert effects == [["gv_item[][]", ["CreateFrame"], ["DialogControlSetVisible"], [], [], []]]
animated = source.replace(
    "DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);",
    'libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),50,50,c_anchorBottom,0,5,'
    'StringToText(""),ColorWithAlpha(0,0,0,0),true,2.0);')
assert index(animated)["widgets"]["controlEffects"][0][4] == ["writeout"]

# The presence of a factory does not certify the complete parent lifetime.
# A surviving parent must still be checked in all generated transfers.
from ums_scenario.fields import generate
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.parser.lexer import tokens, pairs

code, report = generate(source, [], [], expanded=True)
assert f"GraphControl49\tControl\t{child}\t{parent}\tImage\tCreateFrame\t-\t-" in report
assert f"Supported\tControl\t{child}\tProjected stock control" in report
assert f"Partial\tDialog\t{parent}\t" in report
assert f"{parent}=UMSF49_ResolveWindow(k,{parent})" in code
assert f"UMSF49_VerifyWindow(k,{parent})" in code
# Publishing the same image to unknown code must invalidate the certificate.
_, escaped = generate(source + "void Leak(){Unknown(gv_item[1][0]);}", [], [], expanded=True)
assert f"Supported\tControl\t{child}\t" not in escaped

def check(script):
    stream = list(tokens(script))
    return verify_live_owners(stream, pairs(stream), report.splitlines())

assert check(code) == 1
for action in ("SaveRaw", "CheckRaw", "PrepareRaw"):
    prefix = f"UMSF48_{action}(k,{child},"
    assert prefix + parent in code
    try:
        check(code.replace(prefix + parent, prefix + "gv_window[i1]"))
    except ValueError:
        continue
    raise AssertionError(f"Wrong window axis accepted for {action}")
print("PASS paired image transfers and wrong-owner rejection")

# Exercise actual emitted slot allocation, parent allocation and deletion.
# The texture payload stands in for the mod journal in this isolated test.
from widget_vm48 import install, install_dialog_registry, widget_vm
vm = widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
install_dialog_registry(vm)
vm.eval("""
let gv_window=Array(5).fill(0),gv_item=Array.from({length:5},()=>[0,0,0]);
let textures=new Map();
const c_invalidDialogControlId=0,c_triggerControlTypeImage=7;
function DialogControlGetType(id){if(!pictures.has(id))throw Error("stale handle");return 7}
function UMS_RegisterControl(key,id){UMSX_Key(key,0,id)}
function UMS_RegisterDialog(key,id){UMSX_Key(key,0,id)}
function PlayerGroupAll(){return 1}
function DialogSetVisible(){}
function DialogIsModal(id){return engine.has(id)}
function UMSX_DialogControlCreate(panel,type){
 if(type!==7)throw Error("wrong factory");
 return libNtve_gf_CreateDialogItemImage(panel);
}
function UMSX_Control(key,id,save){
 if(save)bank.set(key,textures.get(id));else textures.set(id,bank.get(key));
}
function check(v){if(!v)throw Error("paired cursor rollback")}
""")
for fn in ("UMSF49_ResolveWindow","UMSF48_LiveOwner","UMSF48_SaveRaw","UMSF48_CheckRaw",
           "UMSF48_PrepareRaw","UMS_AutoSave","UMS_AutoPrepareFields"):
    start=code.index(" "+fn+"(")
    install(vm,code[code.rfind("\n",0,start)+1:code.index("\n}",start)+2])
vm.eval("""
for(let i=0;i<100;i++){
    bank.clear();
    for(let p of [1,3]){
        gv_window[p]=DialogCreate();
        let id=gv_item[p][0]=UMSX_DialogControlCreate(gv_window[p],7);
        reverse.set("item"+p,id);textures.set(id,p===1?"":"art"+i);
    }
    UMS_AutoSave();captureWindows();
    for(let p of [1,3]){
        DialogDestroy(gv_window[p]);gv_window[p]=0;gv_item[p][0]=0;
    }
    textures.clear();reverse.clear();
    UMS_AutoPrepareFields();UMS_AutoPrepareFields();
    check(engine.size===2 && pictures.size===2 && errors.length===0);
    for(let p of [1,3]){
        check(pictures.get(gv_item[p][0])===gv_window[p]);
        check(textures.get(gv_item[p][0])===(p===1?"":"art"+i));
    }
    gv_item[3][2]=UMSX_DialogControlCreate(gv_window[3],7);
    UMS_AutoPrepareFields();
    check(!gv_item[3][2] && pictures.size===2 && errors.length===0);
    for(let p of [1,3])DialogDestroy(gv_window[p]);
    reverse.clear();
}
""")
print("PASS 100 paired window and image recreation cycles, sparse cells and duplicate loads")
