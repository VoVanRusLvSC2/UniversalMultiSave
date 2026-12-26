from ums_scenario.compiler.dialogs import project_families
from ums_scenario.fields import generate
source="""int gv_ui;
playergroup gv_team;
void Init(){
    DialogCreate(950,225,c_anchorTop,0,130,true);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),321,49,c_anchorTop,0,50,StringToText(""),"image.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    DialogSetImageVisible(DialogLastCreated(),false);
    DialogSetTransparency(DialogLastCreated(),100.0);
    DialogSetVisible(DialogLastCreated(),gv_team,true);
    gv_ui=DialogLastCreated();
    Wait(0.125,c_timeGame);
    DialogSetTransparency(gv_ui,40.0);
}
"""
import quickjs
from ums_scenario.frontend.recovery_ast import verify_worker
from widget_vm48 import install

image=next(line for line in source.splitlines() if "CreateDialogItemImage" in line)
double=source.replace(image,image+"\n"+image.replace("image.dds","frame.dds"))
code,report=generate(double,[],[],expanded=True)
verify_worker(code)
start=code.index("void UMSX_UI")
body=code[start:code.index("\n}",start)+2]
assert body.count("UMSX_DialogDestroy(")==2
assert "Wait(" not in body and "gv_team" not in body and "40.0" not in body
assert "Partial\tDialog\tgv_ui" in report
vm=quickjs.Context()
install(vm,body)
vm.eval("""
let gv_ui=0,seq=0,fail=0,images=[],retired=[],errors=0;
const c_anchorTop=1,c_triggerImageTypeNormal=1,c_triggerBlendModeNormal=1;
function DialogCreate(){return ++seq}
function DialogLastCreated(){return seq}
function StringToText(x){return x}
function Color(){return 0}
function libNtve_gf_CreateDialogItemImage(id,w,h,a,x,y,label,path){
    if(id!==seq || gv_ui)throw Error("premature handoff");
    images.push(path);
    return images.length===fail ? 0 : images.length;
}
function DialogSetImageVisible(){}
function DialogSetTransparency(){}
function UMSX_DialogDestroy(id){retired.push(id)}
function DataTableSetString(){errors++}
""")
run=body.split("(")[0].split()[1]
assert vm.eval("""
for(let i=0;i<100;i++){
    gv_ui=0;images=[];fail=i%3;
    const count=errors;
    """+run+"""();
    if(fail){
        if(gv_ui || errors!==count+1 || retired[retired.length-1]!==seq)throw Error("leak");
    } else if(gv_ui!==seq || images.join(",")!=="image.dds,frame.dds")throw Error("order");
}
errors===66 && retired.length===errors
""")
for bad in (source.replace(image,"    Wait(0.0,c_timeGame);\n"+image),
            source.replace("321,49","ReadSize(),49"),
            source.replace("gv_team,true","GetTeam(),true"),
            source.replace("gv_ui=DialogLastCreated();","gv_ui=DialogLastCreated(); Use(DialogControlLastCreated());")):
    assert "gv_ui" not in project_families(bad)[0],bad
print("PASS static artwork before publication, failed allocations x100, escapes and waits")

# The public variable is an integer member. A copied record escapes just
# like a copied member, and cannot be retired by the single-owner path.
record=source.replace("int gv_ui;", "struct Panel {int lv_window;}; Panel gv_panel;").replace("gv_ui","gv_panel.lv_window")
record+="""
void InitGlobals(){gv_panel.lv_window=c_invalidDialogId;}
void InitMap(){InitGlobals();Init();}
"""
field="gv_panel.lv_window"
assert project_families(record)[2]=={field:[]}
for bad in (record+"void Borrow(){Other(gv_panel);}",
            record+"void Borrow(){Other(gv_panel.lv_window);}",
            record+"void Borrow(){DialogDestroyAll();}",
            record+"void Borrow(){DialogDestroy(gv_panel.lv_window);}",
            record.replace("InitGlobals();Init();","Init();"),
            record.replace("InitGlobals();Init();","InitGlobals();InitGlobals();Init();"),
            record.replace("gv_panel.lv_window=c_invalidDialogId;", "gv_panel.lv_window=0;")):
    assert field not in project_families(bad)[2],bad
assert field not in project_families(record,include_names={"gv_panel"})[2]
code,report=generate(record,[],[],expanded=True)
verify_worker(code)
assert "DialogLifetime\tDialog\t"+field in report
assert "Partial\tDialog\t"+field in report
vm=quickjs.Context()
for prefix in ("void UMSX_Retire","void UMSX_UI"):
    start=code.index(prefix)
    install(vm,code[start:code.index("\n}",start)+2])
prepare=next(l for l in code.splitlines() if "UMSX_Retire" in l and "UMS_LoadInt" in l)
vm.eval("""
let gv_panel={lv_window:-1}, live=false,life=1,retired=[],images=0,seq=0;
const c_invalidDialogId=-1,c_anchorTop=1,c_triggerImageTypeNormal=1,c_triggerBlendModeNormal=1;
function UMS_LoadBool(){return live}
function UMS_LoadInt(){return life}
function DialogCreate(){return ++seq}
function DialogLastCreated(){return seq}
function UMS_RegisterDialog(k,v){if(v!==0)throw Error("detach")}
function UMSX_DialogDestroy(id){retired.push(id)}
function DialogSetVisible(){throw Error("hidden instead of retired")}
function DialogSetImageVisible(){}
function DialogSetTransparency(){}
function Color(){return 0}
function StringToText(){return ""}
function libNtve_gf_CreateDialogItemImage(){return ++images}
function prepare(k){"""+prepare+"""}
""")
assert vm.eval("""
for(let i=1;i<=100;i++){
 live=true;life=2;prepare("k");prepare("k");
 if(gv_panel.lv_window!==i || images!==i)throw Error("duplicate");
 live=false;life=1;prepare("k");prepare("k");
 if(gv_panel.lv_window!==-1 || retired.length!==i || retired[i-1]!==i)throw Error("stale");
}
true
""")
print("PASS record window lifetime x100, restore from absence, repeated preparation and alias exclusions")

from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.templates import galaxy
def audit(text):
    stream=list(tokens(text))
    verify_live_owners(stream,pairs(stream),report.splitlines())

audit(code)
instrumented=code.replace("libNtve_gf_CreateDialogItemImage(", "UMSX_libNtve_gf_CreateDialogItemImage(")
assert instrumented!=code
audit(instrumented)
for bad in (code.replace("DialogGetTransparency(id)","0.0"),
            code.replace("image.dds","other.dds"),
            code.replace("UMSX_DialogDestroy(umsPair","SkipDestroy(umsPair"),
            code.replace("UMSX_DialogDestroy(gv_panel.lv_window)","UMSX_DialogDestroy(0)"),
            code.replace("DialogSetImageVisible(DialogLastCreated(),false)", "DialogSetImageVisible(DialogLastCreated(),true)"),
            code.replace('UMSF49_ArtRecord("A','UMSF49_ArtRecord("B'),
            code.replace('UMSF49_PrivateWindow(k,gv_panel.lv_window)','true'),
            code.replace('UMS_SaveInt(k+"Life",1)','UMS_SaveInt(k+"Life",2)')):
    assert bad!=code
    try:
        audit(bad)
    except ValueError:
        continue
    raise AssertionError("lifetime transfer missing")
vm=quickjs.Context()
install(vm,galaxy("PrivateWindow49"))
assert vm.eval("""
let row={},payload=true,errors=0;
function libA55E0401_gf_GuiGet(k){return row[k]||""}
function UMS_LoadBool(k){return row["B"+k]==="1"}
function UMSF49_WindowRecord(){return payload}
function DataTableSetString(_,k,msg){if(k!=="UMS.Block")throw Error(msg);errors++}
for (const live of ["","0","1","2"]) {
 for (const life of ["","1","2","3"]) {
    row={BkLive:live,IkLife:life};
    if(UMSF49_ArtRecord("k")!==((live==="0"&&life==="1")||(live==="1"&&life==="2")))throw Error(live+life);
 }
}
row={BkLive:"1",IkLife:"2"};payload=false;
!UMSF49_ArtRecord("k") && errors===15
""")
print("PASS art bank preflight, missing payload, conflicting flags and packed phase mutations")

two=record.replace(image,image+"\n"+image.replace("image.dds","frame.dds"))
code,report=generate(two,[],[],expanded=True)
audit(code)
swapped=code.replace("image.dds","temp.dds").replace("frame.dds","image.dds").replace("temp.dds","frame.dds")
try:
    audit(swapped)
except ValueError as error:
    assert "artwork constructor" in str(error)
else:
    raise AssertionError("reversed decorations accepted")
print("PASS packed art constructor, draw order, retirement and failed child cleanup mutations")
