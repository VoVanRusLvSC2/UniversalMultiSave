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
