"""Private startup anchors remain reachable after the author's locals expire."""
from pathlib import Path
from widget_vm48 import widget_vm, install, install_layout
from ums_scenario.analysis.overwritten_controls import retain_controls
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners

source = """// 🪟
trigger gt_Panel;
int gv_window;
int gv_picture;
void CreateFrame(int w){
    DialogCreate(w,200,c_anchorCenter,0,0,false);
    gv_window=DialogLastCreated();
}
bool Build(bool testConds,bool runActions){
    int lv_left;
    int lv_right;
    lv_left=c_invalidDialogControlId;
    lv_right=c_invalidDialogControlId;
    if(!runActions){return true;}
    CreateFrame(320);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),false);
    lv_left=DialogControlLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,lv_left,c_anchorBottom,0,10);
    lv_right=DialogControlLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    gv_picture=DialogControlLastCreated();
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,lv_right,c_anchorBottom,0,10);
    return true;
}
void Register() {
    gt_Panel=TriggerCreate("Build");
    TriggerAddEventMapInit(gt_Panel);
}
void InitMap(){Register();}
"""

def project(program):
    return retain_controls({}, program)


def claims(program):
    return {entry[1] for entry in index(program)["widgets"]["startupAnchors"]}


assert claims(source) == {"lv_left", "lv_right"}
converted = project(source)
assert project(converted) == converted
assert retain_controls({"other": "void Run(){Register();}"}, source) == source
assert retain_controls({"other": "void Run(){TriggerExecute(gt_Panel,true,false);}"}, source) == source
keys = [line.split("=")[0].strip() for line in converted.splitlines()
        if line.strip().startswith("gv_umsAnchor48_")]
assert len(set(keys)) == 2
assert retain_controls({"other": "int "+keys[0]+";"}, source).count("int gv_umsAnchor48_") == 1
original = converted
for key, name in zip(keys, ("lv_left", "lv_right")):
    original = original.replace(" int "+key+";", "").replace(key, name)
assert original == source
assert project(source.replace("🪟", "Window")) == converted.replace("🪟", "Window")
assert converted.count("DialogControlLastCreated()")==source.count("DialogControlLastCreated()")
print("PASS startup anchor projection preserves UTF-16 offsets, declaration order and native evaluations")

for event in ("TriggerAddEventMapInit(gt_Panel);", "TriggerExecute(gt_Panel,true,false);",
              "Other(gt_Panel);", "Build(false,true);", 'TriggerCreate("Build");'):
    bad = source.replace("Register();", "Register();"+event)
    assert project(bad) == bad
for change in ("Register();Register();", "while(true){Register();}", "Dispatch(Register);",
               "if(true){Register();}", "Register();TriggerCreate(Dynamic());"):
    bad = source.replace("Register();",change)
    assert project(bad) == bad
for change in ("Escape(lv_left);","lv_left=42;","if(runActions){lv_left=0;}"):
    assert "lv_left" not in claims(source.replace("return true;\n}",change+"return true;\n}"))
assert not claims(source+"void DialogControlSetPositionRelative(){}")
assert not claims(source.replace("PlayerGroupAll(),c_anchorTop,lv_left", "Unknown(),c_anchorTop,lv_left").replace(
    "lv_left=DialogControlLastCreated();","lv_left=Other();"))
print("PASS repeated registration, alternate invocations, escaping handles and shadowed setters excluded")

code, report = generate(converted, [], [], expanded=True)
rows = report.splitlines()
stream = list(tokens(code))
assert verify_live_owners(stream,pairs(stream),rows)==3
for key in keys+["gv_picture"]:
    assert f"LiveControl48\tControl\t{key}\tgv_window\tc_triggerControlTypeImage" in rows
    assert "StockPosition\tControl\t"+key in rows
facts = index(converted)["widgets"]
def field(site):
    return facts["widgetOwners"][site][0]
assert {(field(i), parent) for i,parent in facts["relativeControls"]} == {
    (keys[1], keys[0]), ("gv_picture",keys[1])}
assert "CreateFrame(" not in code
print("PASS pre-claim and post-claim edges feed three typed repair and placement routes")

# Exercise the generated passes and the real tracked layout codec. Each
# save replaces the window, all three control IDs and the registry.
def exercise_chain(code, leaf_type):
    stream = list(tokens(code))
    vm = widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
    install_layout(vm)
    layout = Path("mod/tracked/ControlProperties.galaxy").read_text("utf-8-sig")
    vm.eval("let uxLayoutCount=0,uxLayoutPending=false,uxLayoutNames=[],uxLayoutIds=[],uxLayoutPlayers=[];")
    install(vm,layout[layout.index("void UMSX_DrainLayout("):layout.index("// Property 4")])
    for symbol in ("UMSF48_LiveOwner","UMSF48_SaveRaw","UMSF48_CheckRaw","UMSF48_PrepareRaw",
                   "UMS_AutoRefresh","UMS_AutoSave","UMS_AutoPrepareFields"):
        start = code.rfind("\n",0,code.index(" "+symbol+"("))+1
        block = [t for t in stream if t.start >= start]
        opening = next(i for i,t in enumerate(block) if t.text == "{")
        end = block[pairs(block)[opening]].end
        install(vm,code[start:end])
    vm.eval(f"const leafType={leaf_type};")
    vm.eval("""
let leftID=1,rightID=2,gv_picture=3,gv_window=40,gt_Panel=1;
let uxSkipped=0,uxUnknown=0;
const c_triggerControlTypeImage=3,c_triggerControlTypeLabel=4,c_invalidDialogControlId=0,c_maxPlayers=3;
const PlayerGroupSingle=p=>p,StringToInt=Number,StringWord=(s,i)=>s.split(" ")[i-1];
const TriggerGetFunction=()=>"Build";
const anchors=new Map();
function UMS_RegisterTrigger(){}
function UMS_RegisterDialog(){}
function UMS_RegisterControl(key,id){UMSX_Key(key,0,id)}
function UMSX_LayoutKey(id,p){return "layout."+id+"."+p}
function UMS_LoadString(k){return bank.get(k)||""}
function DataTableGetString(_,k){return table.get(k)||""}
function DataTableSetString(_,k,v){
 if(k==="UMS.Block"||k==="UMS.VerifyError")throw Error(v);
 table.set(k,v);
}
const kinds=new Map([[1,3],[2,3],[3,leafType]]);
function DialogControlGetType(id){if(!pictures.has(id))throw Error("dead handle");return kinds.get(id)}
function UMSX_DialogControlCreate(panel,type){
 if(panel!==gv_window||(type!==3&&type!==leafType))throw Error("wrong factory");
 pictures.set(++seq,panel);kinds.set(seq,type);return seq;
}
function UMSX_DialogControlSetPositionRelative(id,p,a,host,r,x,y){
 if(y!==10*(3-p)||r!==2||a!==1||x!==0)throw Error("seat offset");
 anchors.set(id+"."+p,host);
}
function UMSX_StockPosition47(id){
 if(id===leftID)return;
 for(let p=1;p<3;p++){
    let k=UMSX_LayoutKey(id,p);
    table.set(k,"1 2 0 "+10*p);
    table.set(k+"P",id===rightID?leftID:rightID);
 }
}
function UMSX_Control(key,id,save){
 if(id!==leftID)for(let p=1;p<3;p++){
    if(save)UMSX_Layout(key+'u'+p,id,p,true);
    else UMSX_DeferLayout(key+'u'+p,id,3-p);
 }
}
seq=3;
for(let id=1;id<=3;id++)pictures.set(id,gv_window);
for(let n=0;n<100;n++){
 UMS_AutoRefresh();UMS_AutoSave();
 const start=seq;
 gv_window++;leftID=rightID=gv_picture=0;
 pictures.clear();kinds.clear();table.clear();anchors.clear();
 UMS_AutoRefresh();UMSX_BeginLayout();UMS_AutoPrepareFields();UMS_AutoPrepareFields();
 if(anchors.size!==0||uxLayoutCount!==8)throw Error("early placement");
 UMSX_EndLayout();
 if(uxLayoutCount!==0||anchors.size!==4)throw Error("incomplete placement");
 if(kinds.get(gv_picture)!==leafType||kinds.get(leftID)!==3||kinds.get(rightID)!==3)throw Error("wrong kind");
 if(seq!==start+3||uxUnknown||uxSkipped||errors.length)throw Error("repair failed");
 for(let p=1;p<3;p++){
    if(anchors.get(gv_picture+"."+p)!==rightID||anchors.get(rightID+"."+p)!==leftID)
        throw Error("stale chain");
 }
}
""".replace("leftID",keys[0]).replace("rightID",keys[1]))


exercise_chain(code, 3)
print("PASS startup anchor chain x100 with two seats, changed window, fresh controls and duplicate prepare")

animated = converted.replace(
    "DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);\n    gv_picture",
    'libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),100,20,c_anchorTop,0,0,'
    'StringToText(""),ColorWithAlpha(0,0,0,0),true,1.5);\n    gv_picture')
animated_code, animated_report = generate(animated, [], [], expanded=True)
assert "LiveControl48\tControl\tgv_picture\tgv_window\tc_triggerControlTypeLabel" in animated_report
assert "Animated text may restart" in animated_report
exercise_chain(animated_code, 4)
print("PASS animated label x100 inherits fresh anchors after duplicate prepare on swapped seats")

# A styled caption can depend on the button without having its own name.
# The next constructor must not read or export that anonymous handle.
caption = """    libNtve_gf_CreateDialogItemLabel(gv_window,100,20,c_anchorTop,0,0,StringExternal("caption"),Color(100,100,100),false,0.0);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Caption",PlayerGroupAll());
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,gv_picture,c_anchorBottom,0,0);
"""
following = "    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);\n"
anonymous = source.replace("    return true;", caption + following + "    return true;")
retained = project(anonymous)
assert retained.count("gv_umsCaption48_") == 2 and project(retained) == retained
assert retained.count("StringExternal(") == 1
assert retained.index("gv_umsCaption48_", retained.index('StringExternal(')) < retained.index("SetDialogItemStyle")
code, report = generate(retained, [], [], expanded=True)
rows = report.splitlines()
stream = list(tokens(code))
assert verify_live_owners(stream,pairs(stream),rows) == 4
assert any(r.startswith("LiveControl48\tControl\tgv_umsCaption48_") for r in rows)
assert "LiveControl48\tControl\tgv_picture\tgv_window\tc_triggerControlTypeImage" in rows
for bad in (
    anonymous.replace("Register();", "Register();Register();"),
    anonymous.replace('"Caption"', "ChooseStyle()"),
    anonymous.replace(following+"    return", "    lv_left=DialogControlLastCreated();\n"+following+"    return"),
    anonymous.replace(following+"    return", "    DialogControlCreate(DialogControlLastCreated(),c_triggerControlTypeImage);\n    return"),
    anonymous.replace("    libNtve_gf_SetDialogItemStyle", "    Wait(1,c_timeGame);\n    libNtve_gf_SetDialogItemStyle"),
):
    assert "gv_umsCaption48_" not in project(bad)
print("PASS anonymous startup caption retains one handle and the button it follows, rejects late and ambiguous claims")
