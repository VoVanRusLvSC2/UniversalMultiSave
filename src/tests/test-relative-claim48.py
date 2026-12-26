"""Indexed artwork can be positioned relative to a registered sibling."""
from widget_vm48 import widget_vm, install, install_layout, install_dialog_registry
from ums_scenario.fields import generate
from ums_scenario.presentation import binding_key
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners


source = """
int gv_host;
int[4][3] gv_item;
int[4][3] gv_frame;

void Build(int i,int j) {
    DialogCreate(i,100,c_anchorTop,0,0,false);
    gv_host=DialogLastCreated();
    DialogControlCreate(gv_host,c_triggerControlTypeButton);
    gv_item[i][j]=DialogControlLastCreated();
    DialogControlCreate(gv_host,c_triggerControlTypeImage);
    gv_frame[i][j]=DialogControlLastCreated();
    DialogControlSetPositionRelative(gv_frame[i][j],PlayerGroupAll(),c_anchorTop,gv_item[i][j],c_anchorBottom,0,-10);
    libNtve_gf_SetDialogItemDesaturated(gv_frame[i][j],true,PlayerGroupAll());
}
"""


def check(text, accepted):
    code, report = generate(text, [], [], expanded=True)
    target = "LiveControl48\tControl\tgv_frame[i0][i1]\tgv_host\tc_triggerControlTypeImage"
    assert (target in report) == accepted, report
    if accepted:
        assert "LiveOwnerCheck\tControl\tgv_item[i0][i1]\tgv_host" in report
        verify_worker(code)
        stream = list(tokens(code))
        assert verify_live_owners(stream, pairs(stream), report.splitlines())


check(source, True)
check(source.replace("Relative(gv_frame[i][j]", "Relative(DialogControlLastCreated()"), True)
foreign = source.replace("int gv_host;", "int gv_host; int gv_foreign;")
foreign = foreign.replace("DialogControlCreate(gv_host,c_triggerControlTypeButton);",
                          "DialogCreate(i,80,c_anchorTop,0,0,false); gv_foreign=DialogLastCreated(); "
                          "DialogControlCreate(gv_foreign,c_triggerControlTypeButton);")
check(foreign, False)
for before, after in [
    ("gv_item[i][j],c_anchorBottom", "gv_item[j][i],c_anchorBottom"),
    ("gv_item[i][j],c_anchorBottom", "gv_frame[i][j],c_anchorBottom"),
    ("gv_item[i][j],c_anchorBottom", "gv_item[i][Other()],c_anchorBottom"),
    ("0,-10", "0,Other()"),
    ("0,-10", "0,DialogControlLastCreated()"),
    ("[4][3] gv_item", "[4][5] gv_item"),
    ("DialogCreate(i", "DialogCreate(200"),
    ("true,PlayerGroupAll()", "true,GetAudience()"),
    ("gv_item[i][j]=DialogControlLastCreated();", "gv_item[i][j]=Unknown();"),
    ("DialogControlSetPositionRelative", "Wait(1.0,0); DialogControlSetPositionRelative"),
    ("int gv_host;", "void DialogControlSetPositionRelative(){} int gv_host;"),
]:
    assert before in source
    check(source.replace(before, after), False)
print("PASS relative artwork requires a matching owner, equal axes, stable calls and a registered anchor")


# Local layout counters occur after the last setter in generated loops.
# Nothing may consume the old LastCreated ID beyond this tail.
tail = source.replace(
    "    DialogCreate", "    int gap;\n    DialogCreate")
tail = tail.replace("\n}", "\n    GAP\n}")
for step in ("gap += 40;", "gap -= i;", "gap = 2; gap += 4;", "return;"):
    check(tail.replace("GAP", step), True)
for step in ("gap += Next();", "gap = DialogControlLastCreated();",
             "gv_host += 4;", "gap += 4; Remember(DialogControlLastCreated());",
             "gap += 1; DialogControlSetVisible(gv_frame[i][j],PlayerGroupAll(),true);",
             "gap = i++;", "gap += 1; Wait(1.0,0);"):
    check(tail.replace("GAP", step), False)

layout = tail.replace("int gap;", "int gap; int width; int border;")
check(layout.replace("GAP", "gap += 1; width = ((gap * width) - border);"), True)
for effect in ("DialogControlLastCreated()", "Next()", "gap++", "gv_host", "gv_frame[i][j]", "gap / 0"):
    check(layout.replace("GAP", f"width = ((gap * width) - {effect});"), False)
print("PASS arithmetic offsets use only declared integer locals and side-effect-free operators")

predicate = tail.replace("void Build", "bool Build")
check(predicate.replace("GAP", "return true;"), True)
check(predicate.replace("GAP", "return SaveHandle(DialogControlLastCreated());"), False)
check(tail.replace("GAP", "gap += 2; DialogControlCreate(gv_host,c_triggerControlTypeButton);"), True)
check(tail.replace("GAP", "gap += 2; DialogControlCreate(Other(DialogControlLastCreated()),c_triggerControlTypeButton);"), False)
print("PASS local counters may end a claim without crossing aliases, callbacks or later setters")


# A local spacing change cannot change the identity of an indexed label.
style = 'libNtve_gf_SetDialogItemStyle(gv_frame[i][j], "Caption", PlayerGroupAll());'
check(tail.replace("GAP", "gap += 20; " + style), True)
shift = tail.replace("int gap;", "int gap; int column;").replace("[j]", "[column]")
check(shift.replace("GAP", "column += 1; " + style.replace("[j]", "[column]")), False)
check(tail.replace("GAP", "gap += 20; " + style.replace('"Caption"', "TextFromBank()")), False)
art = """
    libNtve_gf_SetDialogItemImage(DialogControlLastCreated(), "Normal.dds", PlayerGroupAll());
    libNtve_gf_SetDialogItemImageType(DialogControlLastCreated(), c_triggerImageTypeNormal, PlayerGroupAll());
    libNtve_gf_SetDialogItemImage2(gv_frame[i][j], "Hover.dds", PlayerGroupAll());
"""
check(tail.replace("GAP", art), True)
for key, value in [
    ('"Hover.dds"', 'NextTexture()'),
    ("c_triggerImageTypeNormal", "GetImageType()"),
    ('"Normal.dds"', 'DialogControlLastCreated()'),
    ('"Hover.dds", PlayerGroupAll()', '"Hover.dds", Audience()'),
    ('Image2(gv_frame[i][j]', 'Image2(gv_frame[j][i]'),
]:
    check(tail.replace("GAP", art.replace(key, value)), False)
check("void libNtve_gf_SetDialogItemImage2(){}\n" + tail.replace("GAP", art), False)
single = source.replace("[4][3]", "").replace("[i][j]", "")
single = single.replace("\n}", "\n    " + style.replace("[i][j]", "") + "\n}")
_, single_report = generate(single, [], [], expanded=True)
assert "LiveControl48\tControl\tgv_frame\tgv_host" in single_report, single_report
print("PASS scalar and indexed styling preserves same-slot identity across independent local changes")


# Constructor arguments are evaluated before the previous ID is replaced.
boundary = tail.replace("GAP", "DialogControlCreate(Owner(),c_triggerControlTypeButton);")
wrapper = "int Owner(){ return Inner(); }\n"
check("int Inner(){return gv_host;}\n" + wrapper + boundary, True)
check("int Inner(){return DialogControlLastCreated();}\n" + wrapper + boundary, False)
check("int Inner(){Wait(0.5,0); return gv_host;}\n" + wrapper + boundary, False)
check("int Inner(){return Owner();}\n" + wrapper + boundary, False)
check("int Inner(){return Outside();}\n" + wrapper + boundary, False)
check("int Owner(){return gv_host;}\n" + wrapper + boundary, False)
check(boundary, False)
check(tail.replace("GAP", "DialogSetPositionRelative(gv_host,c_anchorTop,gv_host,c_anchorBottom,0,1);"), True)
check(tail.replace("GAP", "DialogSetPositionRelative(gv_host,c_anchorTop,gv_host,c_anchorBottom,Other(),1);"), False)


identity = "int Id(int a){return a;}\n"
for argument, accepted in (("gv_host", True), ("DialogControlLastCreated()", False)):
    nested = f"DialogControlCreate(Id(Id({argument})),c_triggerControlTypeButton);"
    check(identity + tail.replace("GAP", nested), accepted)
wrapper = "void BuildNext(int parent){DialogControlCreate(parent,DialogControlLastCreated());}\n"
check(wrapper + tail.replace("GAP", "BuildNext(gv_host);"), False)
for getter in ("IntLoopCurrent", "IntLoopCurrentDeprecated"):
    nested = tail.replace("GAP", f"DialogControlCreate(gv_host+{getter}(),c_triggerControlTypeButton);")
    check(nested, True)
    check(f"int {getter}(){{return DialogControlLastCreated();}}\n" + nested, False)
    check(nested.replace(getter+"()", getter+"(1)"), False)
print("PASS constructor boundaries reject indirect ID reads, yields, recursion and unknown argument effects")


# A local ID used only for a synchronous tint update needs no saved frame.
borrow = """
void Select(int i,int j) {
    int selected;
    selected=c_invalidDialogControlId;
    if (EventPlayer()==i) {
        selected=gv_frame[i][j];
    }
    libNtve_gf_SetDialogItemDesaturated(selected,false,PlayerGroupSingle(EventPlayer()));
}
"""
check(source+borrow, True)
for action in [
    "Wait(1.0,0);", "Opaque();", "Publish(selected);", "selected=gv_item[i][j];",
    "gv_leak=selected;", "return selected;", "selected++;",
    "libNtve_gf_SetDialogItemDesaturated(gv_item[i][j],selected,PlayerGroupAll());",
]:
    check(source+"int gv_leak;"+borrow.replace("    if (EventPlayer()", "    "+action+" if (EventPlayer()"), False)
check(source+borrow.replace("int selected;", "").replace("int i,int j", "int i,int j,int selected"), False)
check(source+"void libNtve_gf_SetDialogItemDesaturated(){}"+borrow, False)
print("PASS synchronous local artwork use rejects leaks, waits, alternate writers and shadowed setters")


# Run the emitted loops, real relative-position serialization and real key
# table. Alternate between surviving and completely missing button grids.
pick = """
int[3] gv_picked;
void Pick(int p,int i,int j){gv_picked[p]=gv_item[i][j];}
"""
code, report = generate(source + borrow + pick, [], [], expanded=True)
button = "LiveControl48\tControl\tgv_item[i0][i1]"
assert button in report and "SelectionBinding48" in report
for extra in ("Publish(gv_picked[1]);", "Publish(gv_item[1][1]);",
              "gv_picked[1]=gv_frame[1][1];", "Publish(gv_frame[1][1]);"):
    bad = source + borrow + pick + "void Leak(){" + extra + "}"
    assert button not in generate(bad, [], [], expanded=True)[1], extra
print("PASS button recreation requires every anchored child and selection to be rebound")
vm = widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
install_layout(vm)
install_dialog_registry(vm)
from ums_scenario.templates import galaxy
install(vm,galaxy("GraphControl49").replace("string issue;",'string issue="";'))
vm.eval("""
const c_maxPlayers=3,c_triggerControlTypeCheckBox=4,c_triggerControlTypeLabel=1;
function UMSX_ControlPayload(k){return bank.has(k+"Type")&&bank.has(k+"Flags")}
function UMSX_FadePayload(k){return !bank.has(k+"F")}
let gv_picked=[0,0,0],gv_host=5,gv_item=[],gv_frame=[],anchors=new Map(),types=new Map(),colors=new Map();
const c_invalidDialogControlId=0,c_triggerControlTypeImage=3,c_triggerControlTypeButton=2;
let uxSkipped=0,uxUnknown=0;
const PlayerGroupSingle=p=>p;
function DataTableGetString(_,k){return table.get(k)||""}
function DataTableSetString(_,k,v){
 if(k==="UMS.Block"||k==="UMS.VerifyError") errors.push([k,v]); else table.set(k,v);
}
function UMS_LoadString(k){return bank.get(k)||""}
function UMS_RegisterControl(key,id){UMSX_Key(key,0,id)}
function UMS_RegisterDialog(){}
function UMSX_LayoutKey(id,p){return "layout."+id+"."+p}
function UMSX_DialogControlSetFullDialog(id,pg,full){
 if(full||pg!==1||!pictures.has(id))throw Error("unexpected stretch");
}
function UMSX_DialogControlSetPositionRelative(id,pg,anchor,parent,rel,x,y){
 if(y!==-10)throw Error("wrong offset");
 anchors.set(id,parent);
}
function DialogControlGetType(id){if(!pictures.has(id))throw Error("dead handle");return types.get(id)}
function UMSX_DialogControlCreate(panel,type){
 if(panel!==gv_host)throw Error("wrong panel");
 pictures.set(++seq,panel);types.set(seq,type);return seq;
}
function UMSX_StockPosition47(id){
 if(types.get(id)!==3)return;
 const k=UMSX_LayoutKey(id,1);
 table.set(k,"1 2 0 -10");
 table.set(k+"P",anchors.get(id));
}
function UMSX_Control(key,id,save){
 if(save){
  bank.set(key+"u1Type",types.get(id)+1);
  bank.set(key+"Seats48",3);
  bank.set(key+"u1Flags",10);
  bank.set(key+"u1full",1);
  bank.set(key+"u1HasW",true);
 }
 if(types.get(id)!==3)return;
 UMSX_Layout(key+"u1",id,1,save);
 if(save)bank.set(key,colors.get(id));else colors.set(id,bank.get(key));
}
function populate(saved,empty=false){
 gv_host++;pictures.clear();types.clear();table.clear();colors.clear();anchors.clear();
 for(let i=0;i<4;i++){
  gv_item[i]=[];gv_frame[i]=[];
  for(let j=0;j<3;j++){
   const button=gv_item[i][j]=empty?0:UMSX_DialogControlCreate(gv_host,2);
   const image=gv_frame[i][j]=(saved ? j!==0 : j===0) ? UMSX_DialogControlCreate(gv_host,3) : 0;
   if(image){anchors.set(image,button);colors.set(image,10*i+j)}
  }
 }
}
""")
button_key = binding_key("gv_item[i0][i1]", "Control")
for symbol in ("UMSF48_Selected"+button_key, "UMSF48_CheckSelection", "UMSF48_SelectionOwner", "UMSF48_SaveRaw", "UMSF48_CheckRaw", "UMSF48_PrepareRaw", "UMSF48_LiveOwner",
               "UMS_AutoRefresh", "UMS_AutoSave", "UMS_AutoPrepareFields", "UMS_AutoCheckFields"):
    start = code.rfind("\n", 0, code.index(" "+symbol+"("))+1
    body = code[start:code.index("\n}", start)+2]
    # Galaxy integer division when decoding flattened grid coordinates.
    for divisor in ("3", "4"):
        body = body.replace("p=p/"+divisor+";", "p=Math.floor(p/"+divisor+");")
    install(vm, body)
vm.eval("""
populate(true);
gv_picked[1]=gv_item[2][1];gv_picked[2]=gv_item[0][2];
UMS_AutoRefresh();UMS_AutoSave();captureWindows();
const missing=Array.from(bank.keys()).find(k=>k.endsWith("_2_1Raw48")&&bank.get(k)===4);
if(!missing)throw Error("saved button missing");
bank.set(missing,1);
if(UMS_AutoCheckFields(false,true)||errors.pop()[0]!=="UMS.Block")throw Error("accepted vacant target");
bank.set(missing,4);
const flags=Array.from(bank.keys()).find(k=>k.endsWith("u1Flags")&&bank.get(k.replace("Flags","Type"))===4);
bank.delete(flags);
if(UMS_AutoCheckFields(false,true)||errors.pop()[0]!=="UMS.Block")throw Error("accepted missing frame flags");
bank.set(flags,10);
for(let n=0;n<100;n++){
 populate(false,n%2===0);gv_picked=[999,999,999];UMS_AutoRefresh();
 if(!UMS_AutoCheckFields(false,true))throw Error("preflight "+JSON.stringify(errors));
 UMS_AutoPrepareFields();
 if(gv_picked[0]!==0||gv_picked[1]!==gv_item[2][1]||gv_picked[2]!==gv_item[0][2])
  throw Error("wrong selection "+JSON.stringify([errors,gv_picked,gv_item]));
 if(uxSkipped||uxUnknown||errors.length||pictures.size!==20)throw Error("incomplete layout");
 for(let i=0;i<4;i++){
  if(gv_frame[i][0]!==0)throw Error("future image");
  for(let j=1;j<3;j++){
   const id=gv_frame[i][j];
   if(anchors.get(id)!==gv_item[i][j]||colors.get(id)!==10*i+j)throw Error("wrong cell");
  }
 }
}
""")
print("PASS relative artwork x100 with new parent and button IDs, missing images and later additions")
