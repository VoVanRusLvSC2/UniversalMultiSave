"""Indexed live controls must use the exact window axes from their AST."""
from widget_vm48 import install_slot_checks, widget_vm, install
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.verification.selections import verify_selections


source = """
int[4] gv_host;
int[4][3] gv_item;
int gv_selected;
void Create(int w){
    DialogCreate(w,100,c_anchorTop,0,0,false);
    DialogSetImageVisible(DialogLastCreated(),false);
}
void Build(int i,int j){
    Create(77);
    gv_host[i]=DialogLastCreated();
    DialogControlCreate(gv_host[i],c_triggerControlTypeButton);
    gv_item[i][j]=DialogControlLastCreated();
}
void Pick(int i,int j){gv_selected=gv_item[i][j];}
"""


def check(text, projection=None, *, extra=()):
    script, report = generate(text, [], [], expanded=True)
    links = [line.split("\t") for line in report.splitlines() if line.startswith("LiveOwnerCheck")]
    if projection is None:
        assert not links, links
        return
    expected = [("gv_item[i0][i1]", projection), *extra]
    assert [(row[2],row[-1]) for row in links] == expected, links
    assert script.count("UMSF48_LiveOwner(k,gv_item[i0][i1]," + projection + ",") == 3
    assert ",gv_item[slot0][slot1]," + projection.replace("[i", "[slot") + ")" in script
    preflight = script.split("bool UMS_AutoCheckFields(")[1]
    if "LiveControl48" in report:
        assert "UMSF48_CheckRaw(k,gv_item[i0][i1]," + projection in preflight
    else:
        assert preflight.index("if (gv_item[i0][i1]>0)") < preflight.index('k="A')
    assert not index(script)["errors"]
    stream = list(tokens(script))
    ends = pairs(stream)
    assert verify_live_owners(stream, ends, report.splitlines()) == len(expected)
    assert verify_selections(stream, ends, report.splitlines()) == 1


check(source, "gv_host[i0]")
check(source.replace("Build(int i,int j){", "Build(int j){ int i=0;"), "gv_host[i0]")
# The dialog may follow the inner axis and can be larger than the control grid.
check(source.replace("gv_host[i]", "gv_host[j]"), "gv_host[i1]")
matrix = source.replace("int[4] gv_host", "int[3][4] gv_host").replace("gv_host[i]", "gv_host[j][i]")
check(matrix, "gv_host[i1][i0]")
for change in [
    "int i;"+source.replace("Build(int i,int j)", "Build(int j)"),
    source.replace("int[4] gv_host", "int[3] gv_host"),
    source.replace("gv_host[i],", "gv_host[i+1],"),
    source.replace("gv_item[i][j]=", "gv_item[i][i]="),
    source.replace("    gv_item", "    i+=1; gv_item"),
    source.replace("    gv_item", "    Wait(0.1,c_timeGame); gv_item"),
    source.replace("    DialogSetImageVisible", "    Unknown(); DialogSetImageVisible"),
    source.replace("    DialogSetImageVisible", "    DialogCreate(1,1,1,1,1,true); DialogSetImageVisible"),
    source + "void Replace(){gv_host[0]=Other();}",
    source + "void Drop(){DialogDestroy(gv_host[0]);}",
    source + "void Shadow(int gv_host){}",
    source + source[source.index("void Build"):source.index("void Pick")].replace("Build","Build2").replace("gv_host[i]","gv_host[j]"),
]:
    check(change)
print("PASS projected dialog arrays, permutations, decoded selection indices and conflicting origins")

# A fixed menu column does not participate in choosing the player's window.
check(source.replace("gv_item[i][j]=", "gv_item[i][1]="), "gv_host[i0]")
check(source.replace("gv_item[i][j]=", "gv_item[0][j]=").replace("gv_host[i]", "gv_host[j]"), "gv_host[i1]")
check(source.replace("gv_item[i][j]=", "gv_item[0][j]="))
check(source.replace("gv_item[i][j]=", "gv_item[i][GetColumn()]="))
print("PASS literal menu columns preserve the dynamic window axis and reject unknown indices")

menu = source.split("void Pick")[0].replace("gv_item[i][j]=", "gv_item[i][1]=").replace(
    "    gv_item[i][1]=DialogControlLastCreated();", """
    gv_item[i][1]=DialogControlLastCreated();
    DialogControlSetEnabled(gv_item[i][1],PlayerGroupSingle(i),false);
    DialogControlCreate(gv_host[i],c_triggerControlTypeButton);
    gv_item[i][2]=DialogControlLastCreated();
    DialogCreate(75,75,c_anchorTopLeft,192,-3,false);
    gv_next[i]=DialogLastCreated();
    DialogSetImageVisible(gv_next[i],false);""")
menu = "int[4] gv_next;"+menu
code, report = generate(menu, [], [], expanded=True)
assert "LiveControl48\tControl\tgv_item[i0][i1]\tgv_host[i0]" in report, report[:900]
assert not index(code)["errors"]
for conflict in [
    menu.replace("[i][2]=", "[i][1]="),
    menu.replace("[i][2]=", "[i][3]="),
    menu.replace("[i][2]=", "[i][j]="),
    menu.replace("Single(i)", "Single(Hide(DialogControlLastCreated()))"),
    menu.replace("192,-3", "192,Store(DialogControlLastCreated())"),
    menu.replace("gv_next[i]=", "gv_next[Alias(DialogControlLastCreated())]="),
    menu.replace("false);\n}", "false); int alias=DialogControlLastCreated();\n}"),
]:
    assert "LiveControl48" not in generate(conflict, [], [], expanded=True)[1]
print("PASS disjoint fixed menu slots, per-seat flags, window handoff and alias rejection")

# Every phase must address the same physical cell. Comparing only the base
# hash misses a swapped axis or a whole column collapsed into one bank key.
def audit_menu(script):
    stream = list(tokens(script))
    return verify_live_owners(stream, pairs(stream), report.splitlines())


assert audit_menu(code) == 1
suffix = '+"_"+IntToString(i0)+"_"+IntToString(i1);'
for fn in ("UMS_AutoCheckFields", "UMS_AutoSave", "UMS_AutoPrepareFields"):
    start = code.index(("bool " if fn=="UMS_AutoCheckFields" else "void ")+fn+"(")
    pos = code.index(suffix,start)
    for wrong in ('+"_"+IntToString(i1)+"_"+IntToString(i0);', '+"_"+IntToString(i0);'):
        try:
            audit_menu(code[:pos]+wrong+code[pos+len(suffix):])
        except ValueError as exc:
            assert "control key" in str(exc), exc
        else:
            raise AssertionError("wrong menu key accepted in "+fn)
print("PASS indexed bank keys reject swapped or missing axes in all three phases")

handoff = source.replace("Create(77);", "DialogCreate(77,100,c_anchorTop,0,0,false);").replace(
    "DialogControlCreate(gv_host[i],", "DialogControlCreate(DialogLastCreated(),")
check(handoff, "gv_host[i0]")
middle = "DialogControlCreate(DialogLastCreated(),"
check(handoff.replace(middle, "DialogSetVisible(DialogLastCreated(),PlayerGroupSingle(i),false); "+middle), "gv_host[i0]")
check(handoff.replace("    gv_item", "    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupSingle(i),true); gv_item"), "gv_host[i0]")
for change in ["i+=1;", "i=j;", "Wait(1,c_timeGame);", "Foo();",
               "DialogCreate(42,1,1,0,0,false);", "gv_host[j]=DialogLastCreated();"]:
    check(handoff.replace(middle, change+middle))
print("PASS indexed LastCreated dialog handoff rejects index drift, alias, replacement and yield")

# Isolated dialog arrays are already serialized. Their cells may still own
# controls outside the isolated group and must participate in projection.

state = ScriptState(widgets={"gv_host[]":"Dialog"})
direct = menu.replace("Create(77);", "DialogCreate(77,100,c_anchorTop,0,0,false);")
code, report = generate(direct, [], [], expanded=True, scripts=state)
assert "AST isolated UI lifetime" in report
assert "LiveControl48\tControl\tgv_item[i0][i1]\tgv_host[i0]" in report
assert audit_menu(code) == 1
assert "LiveOwnerCheck" not in generate(direct+"void End(int i){DialogDestroy(gv_host[i]);}",
                                         [], [], expanded=True, scripts=state)[1]
print("PASS isolated indexed window owns separate menu without bypassing destruction checks")

# Run the generated loops against distinct engine handles, not just a
# projection model. The same saved row is reused across repeated sessions.
vm = widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
install_slot_checks(vm)
vm.eval("""
let gv_host=[31,32,33,34], gv_next=[0,0,0,0], gv_selected=0;
let gv_item=Array.from(gv_host,()=>[0,0,0]), state=new Map();
const c_invalidDialogControlId=0,c_triggerControlTypeButton=2;
function DialogControlGetType(id){if(!pictures.has(id))throw Error("dead handle");return 2}
function UMS_RegisterControl(key,id){UMSX_Key(key,0,id)}
function UMSX_DialogControlCreate(panel,type){
 if(!engine.has(panel)||type!==2)throw Error("wrong factory");
 pictures.set(++seq,panel);return seq;
}
function UMS_LoadString(k){return bank.get(k)}
function UMSX_Control(key,id,save){
 if(save)bank.set(key+"Seats48",1);
 if(save)bank.set(key,state.get(id));else state.set(id,bank.get(key));
}
function expect(ok){if(!ok)throw Error("menu rollback "+JSON.stringify(errors))}
""")
for symbol in ("UMSF48_SaveRaw", "UMSF48_CheckRaw", "UMSF48_PrepareRaw", "UMSF48_LiveOwner",
               "UMS_AutoSave", "UMS_AutoPrepareFields", "UMS_AutoCheckFields"):
    start = code.rfind("\n", 0, code.index(" "+symbol+"("))+1
    install(vm, code[start:code.index("\n}",start)+2])
vm.eval("""
for(let i=0;i<4;i++){
 engine.add(gv_host[i]);
 for(let j=1;j<=2;j++){
  const id=gv_item[i][j]=UMSX_DialogControlCreate(gv_host[i],2);
  reverse.set("initial"+id,id);
  state.set(id,i*10+j);
 }
}
UMS_AutoSave();
expect(samples===8);
for(let n=0;n<100;n++){
 pictures.clear();engine.clear();reverse.clear();state.clear();
 for(let i=0;i<4;i++){
  engine.add(gv_host[i]=1000+4*n+i);
  gv_item[i]=[UMSX_DialogControlCreate(gv_host[i],2),0,0];
 }
 expect(UMS_AutoCheckFields(false,true));
 UMS_AutoPrepareFields();UMS_AutoPrepareFields();
 expect(errors.length===0 && pictures.size===8 && releases===4*(n+1));
 for(let i=0;i<4;i++){
  expect(gv_item[i][0]===0);
  for(let j=1;j<=2;j++){
   let id=gv_item[i][j];
   expect(pictures.get(id)===gv_host[i] && state.get(id)===10*i+j);
  }
 }
}
pictures.set(gv_item[2][1],gv_host[3]);
expect(!UMS_AutoCheckFields(false,true) && errors.pop()[0]==="UMS.Block");
""")
print("PASS generated indexed menu x100, four windows, two columns, retired slots and wrong owner")

# Drop every window, including hidden ones. The serialized panel registration
# is the only source of geometry here. Reusing the child index would transpose
# the saved owners and give the second column a different window.
from ums_scenario.templates import galaxy
from ums_scenario.presentation import binding_key
install(vm,galaxy("WindowGraph49"))
vm.eval("""
const windowKeys=new Map(), modal=new Map();
const libA55E0401_gv_ums_src=1,libA55E0401_gv_ums_sec="test";
function UMSX_BankKeyExists(src,sec,k){return src===1 && sec==="test" && bank.has(k)}
const StringToInt=Number,PlayerGroupAll=()=>1;
function libA55E0401_gf_GuiGet(k){return bank.get(k)||""}
const StringLength=s=>s.length, StringSub=(s,a,b)=>s.slice(a-1,b), StringFind=(s,v)=>s.indexOf(v)+1;
function StringWord(s,i){return s.split(" ")[i-1]||""}
function DialogSetVisible(id,players,v){expect(!v)}
function UMS_RegisterDialog(k,id){windowKeys.set(k,id)}
function DialogIsModal(id){return modal.get(id)}
function DialogCreate(w,h,a,x,y,b){
 expect(w===77 && h===100 && a===2 && x===-7 && y===0);
 engine.add(++seq);modal.set(seq,b);return seq;
}
const root="@key";
for(let n=0;n<100;n++){
 pictures.clear();engine.clear();state.clear();reverse.clear();
 for(let i=0;i<4;i++){
    gv_host[i]=0;gv_item[i]=[0,0,0];
    bank.set("NameUIdialog_"+root+"_"+i,"");
    bank.set("imgdialog_"+root+"_"+i,"");
    bank.set("dialog_"+root+"_"+i,"0 1 77 100 2 -7 0 1 0 0 1 0 0 "+(i%2));
 }
 let k="dialog_"+root+"_2",good=bank.get(k);
 for(const prefix of ["NameUI","img"]){
    bank.delete(prefix+k);
    expect(!UMS_AutoCheckFields(false,true));
    expect(errors.pop()[0]==="UMS.Block" && engine.size===0);
    bank.set(prefix+k,"");
 }
 bank.set(k,"0 1 77");expect(!UMS_AutoCheckFields(false,true));
 expect(errors.pop()[0]==="UMS.Block" && engine.size===0);
 for(const [column,value] of [[0,"mask"],[1,"2"],[7,"garbage"],[7,"1.2.3"],[7,".0"],[7,"-"],[7,"0.123456"],[8,"-1"],[10,"order"],[11,"channel"],[12,"3"],[13,"2"]]){
    let pieces=good.split(" ");pieces[column]=value;
    bank.set(k,pieces.join(" "));expect(!UMS_AutoCheckFields(false,true));
    expect(errors.pop()[0]==="UMS.Block" && engine.size===0);
 }
 bank.set(k,good.replace(" 0 1 0 0 1 "," 0 1.23456 0 0 1 "));
 expect(UMS_AutoCheckFields(false,true));
 UMS_AutoPrepareFields();UMS_AutoPrepareFields();
 expect(engine.size===4 && pictures.size===8 && errors.length===0);
 for(let i=0;i<4;i++){
    expect(windowKeys.get(root+"_"+i)===gv_host[i] && DialogIsModal(gv_host[i])===(i%2===1));
    for(let j=1;j<=2;j++)expect(pictures.get(gv_item[i][j])===gv_host[i] && state.get(gv_item[i][j])===10*i+j);
 }
}
""".replace("@key",binding_key("gv_host[i0]","Dialog")))
print("PASS graph rebuild x100 with missing hidden parents, distinct modal states and damaged constructor")

vm.eval("""
const c_playerTypeUser=1,c_playerStatusActive=1;
function UMS_GetMappedPlayer(p){return 3-p}
function PlayerStatus(){return 1}
function PlayerType(){return 1}
function UMSX_OverlayIndex(){return 0}
let expectedSeat=2;
function UMSX_WindowVisibility(id,overlay,p,read){expect(read);return p===expectedSeat}
let fullscreen=false;
function DialogIsFullscreen(){return fullscreen}
function DialogGetWidth(){return 77}
function DialogGetHeight(){return 100}
function DialogIsEnabled(){return true}
let alpha=1.23456;
const StringToFixed=Number;
function DialogGetTransparency(){return alpha}
function DialogIsImageVisible(){return false}
let texture=""; function DialogGetImage(){return texture}
function DialogGetRenderPriority(){return 1}
function DialogGetChannel(){return 0}
function DialogIsOffscreen(){return false}
let probeKey=root+"_2", probeId=gv_host[2];
let dataKey="dialog_"+probeKey;
let sample=bank.get(dataKey).split(" ");
sample[0]="2";bank.set(dataKey,sample.join(" "));
expect(UMSF49_VerifyWindow(probeKey,probeId));
for(const value of [0,100,1.235,1.234]){
 alpha=value;
 expect(!UMSF49_VerifyWindow(probeKey,probeId) && errors.pop()[1].includes("transparency"));
}
alpha=1.23456;
texture="future";
expect(!UMSF49_VerifyWindow(probeKey,probeId) && errors.pop()[1].includes("texture"));
texture="";
expectedSeat=1;
expect(!UMSF49_VerifyWindow(probeKey,probeId) && errors.pop()[1].includes("visibility"));
expectedSeat=2;
for(const i of [2,3]){
 let bad=sample.slice();bad[i]="0";bank.set(dataKey,bad.join(" "));
 expect(!UMSF49_VerifyWindow(probeKey,probeId) && errors.pop()[1].includes(i===2?"width":"height"));
 fullscreen=true;
 expect(UMSF49_VerifyWindow(probeKey,probeId));
 fullscreen=false;
}
for(const i of [1,8,10,11,12,13]){
 let bad=sample.slice();bad[i]=String(1-Number(bad[i]));bank.set(dataKey,bad.join(" "));
 expect(!UMSF49_VerifyWindow(probeKey,probeId) && errors.pop()[0]==="UMS.VerifyError");
}
bank.set(dataKey,sample.join(" "));
expect(UMSF49_VerifyWindow(probeKey,probeId));
""")
print("PASS post-restore window flags, channel, priority and remapped curtain visibility")

style = 'libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Title",PlayerGroupAll());'
styled = handoff.replace(middle, "libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),10,10,c_anchorTop,0,0,StringToText(\"\"),Color(1,1,1),false,0.0);"+style+middle)
check(styled, "gv_host[i0]")
check(handoff.replace("    gv_item",style+" gv_item"), "gv_host[i0]")
for change in [style.replace('"Title"', 'Other()'),style.replace('"Title"', 'i++'),
               style.replace("PlayerGroupAll()", "PlayerGroupSingle(i++)")]:
    check(styled.replace(style,change))
check(styled+'void libNtve_gf_SetDialogItemStyle(int id,string style,playergroup g){}')
print("PASS indexed parent across stock decorators rejects shadowed functions and index writes")

branch="if(j>0){DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel);"+style+"}"
check(handoff.replace(middle,branch+middle),"gv_host[i0]")
for change in ["else{i=0;}","else{j++;}","else{Wait(0,c_timeGame);}",
               "else{gv_host[i]=DialogLastCreated();}","else{Other();}","else{if(i>1){i+=1;}}"]:
    check(handoff.replace(middle,branch+change+middle))
print("PASS indexed parent survives independent branches, including rejection of writes on the alternate path")

listBranch = "if(j>0){DialogControlCreate(DialogLastCreated(),c_triggerControlTypePulldown);gv_menu[i]=DialogControlLastCreated();}"
check("int[4] gv_menu;"+handoff.replace(middle,listBranch+middle),"gv_host[i0]",
      extra=(("gv_menu[i0]", "gv_host[i0]"),))
check("int[4] gv_menu;"+handoff.replace(middle,listBranch.replace("gv_menu[i]","gv_menu[i++]")+middle))
