"""Trace a window through dimension reads in an intermediate constructor."""
from widget_vm48 import widget_vm, install
from ums_scenario.fields import generate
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
assert "LiveControl48" not in report and "SplitChild48" not in report
builder = "UMSX_UI" + binding_key("gv_window", "Dialog")
vm = widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
vm.eval("""
let gv_window=0,gv_child=[0,0,0,0],restored=0;
const DialogGetWidth=()=>24,DialogGetHeight=()=>12,c_triggerImageTypeBorder=2,c_triggerControlTypeLabel=3;
const DialogControlCreate=libNtve_gf_CreateDialogItemImage;
function UMSX_Control(key,id,save){
 if(pictures.get(id)!==gv_window)throw Error("wrong window");
 if(!save)restored++;
}
function UMS_LoadString(k){return bank.get(k)}
""")
for fn in (builder, "UMSF48_LiveOwner", "UMS_AutoSave", "UMS_AutoPrepareFields", "UMS_AutoCheckFields"):
    start = code.index(" " + fn + "(")
    install(vm, code[code.rfind("\n", 0, start)+1:code.index("\n}", start)+2])
vm.eval(builder + "(); UMS_AutoSave();")
vm.eval("""
for(let i=0;i<100;i++){
 DialogDestroy(gv_window);gv_window=0;gv_child.fill(0);
 UMS_AutoPrepareFields();UMS_AutoPrepareFields();
 if(engine.size!==1 || pictures.size!==5 || restored!==8*(i+1) || errors.length)
     throw Error("missing or duplicate child");
}
gv_child[2]=DialogControlCreate(DialogCreate(),3);
if(UMS_AutoCheckFields(false,true)||errors.pop()[0]!=="UMS.Block")throw Error("foreign child accepted");
""")
print("PASS projected loop x100 checks the parent without recreating a second set of children")
