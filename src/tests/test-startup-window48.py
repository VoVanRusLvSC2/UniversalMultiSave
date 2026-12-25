"""Recreate a private startup window independently of its live children."""
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key
from ums_scenario.verification.live_owners import verify_live_owners

source = """trigger gt_Show;
int gv_frame;
int gv_image;
int gv_text;
void Frame(int width, int height, int a, bool show, playergroup audience, string texture){
    DialogCreate(width,height,a,0,-12,true);
    DialogSetImageVisible(DialogLastCreated(),false);
    DialogSetVisible(DialogLastCreated(),audience,show);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),width,height,c_anchorCenter,0,0,StringToText(""),texture,c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_frame=DialogLastCreated();
}
bool Show(bool testConds,bool runActions){
    int width;
    width=500;
    if(!runActions){return true;}
    Frame(width,200,c_anchorCenter,false,PlayerGroupAll(),"art.dds");
    DialogControlCreate(gv_frame,c_triggerControlTypeImage);
    gv_image=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),100,20,c_anchorTop,0,0,StringToText(""),Color(100,100,100),true,1.0);
    gv_text=DialogControlLastCreated();
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,gv_image,c_anchorBottom,0,0);
    return true;
}
void Register(){
    gt_Show=TriggerCreate("Show");
    TriggerAddEventMapInit(gt_Show);
}
void InitMap(){Register();}
"""
code,report=generate(source,[],[],expanded=True)
owner=binding_key("gv_frame","Dialog")
factory="UMSX_UI"+owner
assert f"void {factory}()" in code, report
assert report.count("SplitChild48\tControl\t")==2
assert "DialogCreate(500,200,c_anchorCenter,0,-12,true)" in code
assert "art.dds" in code and "Frame(width" not in code
stream=list(tokens(code))
assert verify_live_owners(stream,pairs(stream),report.splitlines())==2
for changed in (
    source.replace("width=500;", "width=Choose();"),
    source.replace("width=500;", "width=500;width+=5;"),
    source.replace("width=500;", "if(runActions){width=500;}"),
    source.replace("Register();", "Register();Register();"),
    source.replace("gv_frame=DialogLastCreated();", "Reward();gv_frame=DialogLastCreated();"),
    source.replace("gv_image=DialogControlLastCreated();", ""),
    source.replace("gv_text=DialogControlLastCreated();", ""),
    source.replace("Frame(width,200", "Frame(Width(),200"),
    source.replace("return true;\n}", "Wait(1,c_timeGame);return true;\n}"),
    source+'void Other(){Frame(1,2,3,false,PlayerGroupAll(),"");}',
    source+'void Other(){DialogControlCreate(gv_frame,c_triggerControlTypeButton);}',
):
    rebuilt,_=generate(changed,[],[],expanded=True)
    assert f"void {factory}()" not in rebuilt,changed
print("PASS startup window projection requires unique immutable arguments and complete child ownership")

from widget_vm48 import widget_vm, install

vm=widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
for name in (factory,"UMSF48_LiveOwner","UMSF48_SaveRaw","UMSF48_CheckRaw",
             "UMSF48_PrepareRaw","UMS_AutoSave","UMS_AutoPrepareFields","UMS_AutoCheckFields"):
    start=code.index(" "+name+"(")
    opening=next(i for i,t in enumerate(stream) if t.start>=start and t.text=="{")
    install(vm,code[code.rfind("\n",0,start)+1:stream[pairs(stream)[opening]].end])
vm.eval("""
let gv_frame=0,gv_image=0,gv_text=0,gt_Show=1,failed=false;
const types=new Map(),PlayerGroupAll=()=>[1,2];
const c_triggerControlTypeImage=3,c_triggerControlTypeLabel=4,c_invalidDialogControlId=0;
function TriggerGetFunction(){return "Show"}
function UMS_LoadString(k){return bank.get(k)}
function UMS_RegisterControl(key,id){UMSX_Key(key,0,id)}
function UMSX_Control(key,id,save){if(pictures.get(id)!==gv_frame)throw Error("wrong window")}
function DialogSetVisible(id,players,value){if(!engine.has(id)||value)throw Error("exposed early")}
function DialogSetImageVisible(id,v){if(!engine.has(id)||v)throw Error("background")}
function UMSX_DialogDestroy(id){DialogDestroy(id)}
function DialogControlGetType(id){return types.get(id)}
function UMSX_DialogControlCreate(panel,type){
 if(!engine.has(panel))throw Error("child before owner");
 types.set(++seq,type);pictures.set(seq,panel);return seq;
}
const draw=libNtve_gf_CreateDialogItemImage;
libNtve_gf_CreateDialogItemImage=function(panel,width,height,a,x,y,text,texture){
 if(width!==500||height!==200||texture!=="art.dds")throw Error("wrong decoration");
 return failed?0:draw(panel);
}
const key="%sLive";
for(let run=0;run<100;run++){
 gv_frame=DialogCreate();
 gv_image=UMSX_DialogControlCreate(gv_frame,3);gv_text=UMSX_DialogControlCreate(gv_frame,4);
 reverse.set("photo",gv_image);reverse.set("caption",gv_text);
 bank.clear();UMS_AutoSave();
 DialogDestroy(gv_frame);gv_frame=gv_image=gv_text=0;types.clear();reverse.clear();
 bank.set(key,false);
 if(UMS_AutoCheckFields(false,true)||engine.size||errors.pop()[0]!=="UMS.Block")throw Error("absent parent");
 bank.set(key,true);
 if(!UMS_AutoCheckFields(false,true))throw Error("missing preflight");
 failed=true; UMS_AutoPrepareFields();
 if(gv_frame||engine.size||pictures.size||!errors.length||errors.some(e=>e[0]!=="UMS.VerifyError"))throw Error("leak");
 errors.length=0;failed=false;
 UMS_AutoPrepareFields();UMS_AutoPrepareFields();
 if(engine.size!==1||pictures.size!==3||types.get(gv_text)!==4||types.get(gv_image)!==3||errors.length)
     throw Error("duplicate or incomplete window");
 DialogDestroy(gv_frame);types.clear();reverse.clear();
}
"""%owner)
print("PASS startup window x100 with new IDs, missing owner, failed decoration cleanup and duplicate preparation")
