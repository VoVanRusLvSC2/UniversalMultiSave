"""Resume two independent motion loops without inheriting the last native ID."""
import re

from ums_scenario.compiler.frames import frame_io
from ums_scenario.templates import galaxy
from ums_scenario.waits import wait_worker
from widget_vm48 import widget_vm, install

source = """int x;
int y;
int angle;
int width;
string asset;
color tint;
fixed opacity;
// Actions
if (!runActions) {return true;}
x = origin;
y = 0;
angle = 0;
width = size;
asset = art;
tint = shade;
opacity = level;
DialogCreate(500,500,c_anchorCenter,0,0,false);
DialogSetImageVisible(DialogLastCreated(),false);
DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
libNtve_gf_CreateDialogItemImage(DialogLastCreated(),width,32,c_anchorCenter,0,0,StringToText(""),asset,c_triggerImageTypeNormal,false,Color(1,2,3),c_triggerBlendModeNormal);
DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,opacity);
libNtve_gf_SetDialogItemDesaturationColor(DialogControlLastCreated(),tint,PlayerGroupAll());
while ((y < 6)) {
    libNtve_gf_SetDialogItemRotation(DialogControlLastCreated(),angle,PlayerGroupAll());
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorCenter,x,y);
    angle += 9;
    x -= 1;
    y += 2;
    Wait(0.125,c_timeGame);
}
UMSL47_DialogDestroy(DialogLastCreated());
return true;"""
identity = galaxy("WidgetIdentity")
worker, count, fields = wait_worker("gt_Event", source, 1, identity)
assert fields["motion"]==fields["motionepoch"]==fields["color"]==fields["fixed"]==fields["string"]==1
assert worker.count("asset = art;")==1 and "DialogDestroy(DialogLastCreated())" not in worker
runtime = frame_io({1:("gt_Event",worker,count,fields)},0)
assert 'UMS_LoadBool(k+"motion1")' in runtime
assert 'k=key+"motionepoch' not in runtime
assert 'UMSW48_MotionLive(uwMotion48Panel,uwMotion48Generation)' in worker
assert "UMSW48_ReleaseMotion(uwDatamotion1[i],uwDatamotionepoch1[i])" in runtime
for unsafe in (source.replace("0.0,opacity", "1.0,opacity"),
               source.replace("x -= 1;", "Grant(); x -= 1;"),
               source.replace("width,32", "RandomInt(1,4),32"),
               source.replace("x -= 1;", "width += 1;")):
    assert not wait_worker("gt_Event",unsafe,1,identity)[2].get("motion")

vm=widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
install(vm,identity)
install(vm,galaxy("WaitMotion48"))
codec=runtime.split("void UMSW_Fields(",1)[1].split("\n}",1)[0]
install(vm,"void UMSW_Fields("+codec+"\n}")
install(vm,re.sub(r"\b(fixed|color) ", "int ", worker))
for kind, width in fields.items():
    for j in range(1,width+1):
        vm.eval(f"let uwData{kind}{j}=[];")
vm.eval("""
let origin=20,size=12,art="a",shade=7,level=55.5,claim=0,slot=1,now=0;
let uwOwner=[0,1,1],uwStep=[0,1,1],uwDeadline=[0,.125,.125],gt_Event=1;
let poses=[],drawn=[],sleepCount=0,runUntil=0;
const GameGetMissionTime=()=>now,UMS_IsLoading=()=>false,UMSX_Held=()=>false;
let UMSW_Claim=()=>claim,UMSW_Park=()=>slot,UMSW_Sleep=()=>++sleepCount<=runUntil;
const UMS_SaveColor=UMS_SaveInt, UMS_SaveReal=UMS_SaveInt;
const UMS_LoadColor=UMS_LoadInt, UMS_LoadReal=UMS_LoadInt, UMS_LoadString=k=>bank.get(k);
const DialogSetImageVisible=()=>{},DialogSetVisible=()=>{},PlayerGroupAll=()=>1;
let spin,opacity,color;
function DialogControlFadeTransparency(i,g,t,v){opacity=v}
function libNtve_gf_SetDialogItemDesaturationColor(i,c,g){color=c}
function libNtve_gf_SetDialogItemRotation(i,v,g){spin=v}
function DialogControlSetPosition(i,g,a,x,y){poses.push([pictures.get(i),x,y,spin,opacity,color])}
const createImage=libNtve_gf_CreateDialogItemImage;
libNtve_gf_CreateDialogItemImage=(p,w,h,a,x,y,t,img)=>{drawn.push([p,w,img]);return createImage(p)};
function check(v){if(!v)throw Error(JSON.stringify([poses,drawn]))}
UMSW_Run1();UMSW_Fields(1,"a",true);
slot=2;origin=80;size=34;art="b";shade=3;level=25;
UMSW_Run1();UMSW_Fields(2,"b",true);
UMSW48_ReleaseMotion(uwDatamotion1[1],uwDatamotionepoch1[1]);UMSW48_ReleaseMotion(uwDatamotion1[2],uwDatamotionepoch1[2]);
const foreign=DialogCreate();
for(let j=0;j<100;j++){
 for(let i of [2,1]){
    slot=i;claim=i;UMSW_Fields(i,i===1?"a":"b",false);
    sleepCount=0;runUntil=1;
    UMSW_Run1();
    const id=uwDatamotion1[i];
    check(UMSW48_MotionLive(id,uwDatamotionepoch1[i]) && engine.has(foreign));
    const x=i===1?20:80;
    check(JSON.stringify(poses.at(-2))===JSON.stringify([id,x,0,0,i===1?55.5:25,i===1?7:3]));
    check(JSON.stringify(poses.at(-1))===JSON.stringify([id,x-1,2,9,i===1?55.5:25,i===1?7:3]));
    check(JSON.stringify(drawn.at(-1))===JSON.stringify([id,i===1?12:34,i===1?"a":"b"]));
    UMSW48_ReleaseMotion(id,uwDatamotionepoch1[i]);
    check(engine.size===1);
 }
}
const reused=UMSW48_BeginMotion(UMSL47_DialogCreate());
const oldGeneration=UMSL47_Epoch("UMS47.DG."+reused);
UMSL47_DialogDestroy(reused);engine.add(reused);UMSL47_RegisterDialog(reused);
UMSW48_ReleaseMotion(reused,oldGeneration);
check(engine.has(reused));
UMSW48_BeginMotion(reused);
const fresh=UMSL47_Epoch("UMS47.DG."+reused);
check(fresh>oldGeneration && UMSW48_MotionLive(reused,fresh));
UMSW48_ReleaseMotion(reused,oldGeneration);
check(engine.has(reused));
UMSW48_ReleaseMotion(reused,fresh);
check(!engine.has(reused));
""")
print("PASS animated panels x100, independent pose, arguments, next step and recycled owner")

from ums_scenario.verification.widget_factory import verify_motion_panels
from ums_scenario.parser.lexer import tokens, pairs
rows = ["MotionPanel48\t1\tgt_Event"]
stream = list(tokens(runtime))
assert verify_motion_panels(stream, pairs(stream), rows)==1
for source in (runtime.replace("UMSW48_ReleaseMotion(uwMotion48Panel,uwMotion48Generation)", "DialogDestroy(DialogLastCreated())"),
               runtime.replace("uwDatamotionepoch1[uwSlot]=uwMotion48Generation;", "", 1),
               runtime.replace("UMSW48_MotionLive(uwDatamotion1[i],uwDatamotionepoch1[i])", "true")):
    stream = list(tokens(source))
    try:
        verify_motion_panels(stream, pairs(stream), rows)
    except ValueError:
        continue
    raise AssertionError("altered moving panel accepted")

notice = """text message;
fixed duration;
// Actions
if (!runActions) {return true;}
message = inbox;
duration = seconds;
DialogCreate(300,120,c_anchorCenter,0,0,false);
DialogSetImageVisible(DialogLastCreated(),false);
libNtve_gf_CreateDialogItemImage(DialogLastCreated(),300,120,c_anchorCenter,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(1,2,3),c_triggerBlendModeNormal);
libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),280,100,c_anchorCenter,0,-10,(StringExternal("title") + message),Color(1,2,3),false,2.0);
libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Title",PlayerGroupAll());
DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
Wait(duration,c_timeGame);
DataTableSetBool(true,"UMS.ui.retired."+IntToString(DialogLastCreated()),true);
UMSL47_DialogDestroy(DialogLastCreated());
return true;"""
worker, count, fields = wait_worker("gt_Event", notice, 1, identity)
assert fields["motion"]==fields["text"]==1
assert worker.count("message = inbox;")==1
runtime=frame_io({1:("gt_Event", worker, count, fields)},0)
stream=list(tokens(runtime))
assert verify_motion_panels(stream,pairs(stream),rows)==1
install(vm,re.sub(r"\b(fixed|text) ", "int ", worker))
codec=runtime.split("void UMSW_Fields(",1)[1].split("\n}",1)[0]
install(vm,"void UMSW_Fields("+codec+"\n}")
vm.eval("""
let inbox="first",seconds=5,uwDatatext1=[],label="",delay=0;
const StringExternal=k=>k+":",UMS_SaveText=UMS_SaveString,UMS_LoadText=UMS_LoadString;
function libNtve_gf_CreateDialogItemLabel(p,w,h,a,x,y,t){
 label=t;return createImage(p);
}
function libNtve_gf_SetDialogItemStyle(){}
UMSW_Sleep=(index,remaining)=>{delay=remaining;return false};
slot=1;claim=0;UMSW_Run1();UMSW_Fields(1,"notice",true);
check(delay===5 && label==="title:first");
UMSW48_ReleaseMotion(uwDatamotion1[1],uwDatamotionepoch1[1]);
inbox="future";seconds=20;uwDeadline[1]=1.25;
UMSW_Fields(1,"notice",false);claim=1;UMSW_Run1();
check(label==="title:first" && delay===1.25);
check(engine.has(foreign) && UMSW48_MotionLive(uwDatamotion1[1],uwDatamotionepoch1[1]));
""")
print("PASS notice caption and remaining duration restored without rereading trigger arguments")
