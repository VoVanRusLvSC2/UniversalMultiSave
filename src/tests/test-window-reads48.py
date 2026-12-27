"""Trace a window through dimension reads in an intermediate constructor."""
from widget_vm48 import widget_vm, install
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.presentation import binding_key
from ums_scenario.frontend.recovery_ast import index


def owner(script):
    tree = index(script)
    assert not tree["errors"]
    rows = tree["widgets"]["widgetOwners"]
    return next(parent for field, _, parent in rows if field == "gv_child[]")


script = """
int gv_window;
int[4] gv_child;
void Init() {
    int i;
    DialogCreate(1,2,3,4,5,false);
    gv_window = DialogLastCreated();
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),
        DialogGetWidth(DialogLastCreated()), DialogGetHeight(DialogLastCreated()),
        c_anchorCenter,0,0,StringToText(""),"frame",c_triggerImageTypeBorder,
        true,Color(100,100,100),c_triggerBlendModeNormal);
    i=0;
    for (;i<4;i+=1) {
        DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel);
        gv_child[i] = DialogControlLastCreated();
    }
}
"""
assert owner(script) == "#" + str(script.index("DialogCreate("))
for unsafe in ("DialogGetWidth()", "DialogGetWidth(Unknown())",
               "DialogGetWidth(DialogLastCreated(),0)", "OtherWidth(gv_window)"):
    assert owner(script.replace("DialogGetWidth(DialogLastCreated())", unsafe)) == "?"
assert owner(script + "int DialogGetWidth(int d){DialogCreate(1,2,3,4,5,false);return d;}") == "?"
print("PASS indexed children retain window across verified dimension reads, rejecting shadows and nested unknowns")

code, report = generate(script, [], [], expanded=True)
assert "LiveOwnerCheck\tControl\tgv_child[i0]\tgv_window" in report
assert "LiveControl48" in report and "ProjectedChild48" in report and "SplitChild48" not in report
builder = "UMSX_UI" + binding_key("gv_window", "Dialog")
stream = list(tokens(code))
assert verify_live_owners(stream, pairs(stream), report.splitlines()) == 1
for broken in (report.replace("ProjectedChild48", "Untracked"), report + report):
    try:
        verify_live_owners(stream, pairs(stream), broken.splitlines())
    except ValueError:
        pass
    else:
        raise AssertionError("invalid projection manifest accepted")
from widget_vm48 import install_slot_checks
vm = widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
install_slot_checks(vm)
from widget_vm48 import install_dialog_registry
install_dialog_registry(vm,builder=True)
vm.eval("""
let gv_window=0,gv_child=[0,0,0,0],restored=0,repairs=0;
const c_invalidDialogControlId=0;
function DialogControlGetType(id){if(!pictures.has(id))throw Error("stale handle");return 3}
function UMS_RegisterDialog(key,id){UMSX_Key(key,0,id)}
function UMS_RegisterControl(key,id){UMSX_Key(key,0,id)}
function UMSX_DialogControlCreate(panel,type){
 if(type!==3)throw Error("wrong repair type");
 repairs++;return DialogControlCreate(panel,type);
}
const DialogGetWidth=()=>24,DialogGetHeight=()=>12,c_triggerImageTypeBorder=2,c_triggerControlTypeLabel=3;
const DialogControlCreate=libNtve_gf_CreateDialogItemImage;
function UMSX_Control(key,id,save){
 if(save)bank.set(key+"Seats48",1);
 if(pictures.get(id)!==gv_window)throw Error("wrong window");
 if(!save)restored++;
}
function UMS_LoadString(k){return bank.get(k)}
""")
for fn in (builder, "UMSF48_LiveOwner", "UMSF48_SaveRaw", "UMSF48_CheckRaw", "UMSF48_PrepareRaw", "UMS_AutoRefresh", "UMS_AutoSave", "UMS_AutoPrepareFields", "UMS_AutoCheckFields"):
    start = code.index(" " + fn + "(")
    install(vm, code[code.rfind("\n", 0, start)+1:code.index("\n}", start)+2])
vm.eval(builder + "(); UMS_AutoRefresh();UMS_AutoSave();captureWindows();")
vm.eval("""
for(let i=0;i<100;i++){
 DialogDestroy(gv_window);gv_window=0;gv_child.fill(0);
 UMS_AutoPrepareFields();UMS_AutoPrepareFields();
 if(engine.size!==1 || pictures.size!==5 || restored!==8*(i+1) || errors.length)
     throw Error("missing or duplicate child");
}
if(repairs!==0)throw Error("parent allocated twice");
const original=gv_child.slice();
DialogControlDestroy(gv_child[2]);gv_child[2]=0;
UMS_AutoPrepareFields();UMS_AutoPrepareFields();
if(repairs!==1 || pictures.size!==5 || errors.length || !gv_child[2])throw Error("missing repair");
for(const i of [0,1,3])if(gv_child[i]!==original[i])throw Error("replaced sibling");
DialogControlDestroy(gv_child[1]);gv_child[1]=0;
UMS_AutoRefresh();UMS_AutoSave();captureWindows();
gv_child[1]=DialogControlCreate(gv_window,3);
UMS_AutoPrepareFields();
if(gv_child[1] || pictures.size!==4 || errors.length)throw Error("future slot survived");
gv_child[2]=DialogControlCreate(DialogCreate(),3);
if(UMS_AutoCheckFields(false,true)||errors.pop()[0]!=="UMS.Block")throw Error("foreign child accepted");
""")
print("PASS projected loop x100 reuses siblings, repairs a missing child and clears future slots")
