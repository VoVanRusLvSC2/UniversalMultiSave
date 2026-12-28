"""Resume a phased control after the selected or rescue bank is gone."""
import quickjs

from ums_scenario.compiler.sequence_fades import fixed_key, stage_fades
from ums_scenario.presentation import binding_key
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.templates import galaxy
from widget_vm48 import install


template=galaxy("SequenceFade50")
verify_worker(template)
key='"'+binding_key("gv_icons[i0]","Control")+'"+"_"+IntToString(2)'
assert fixed_key(key) and not fixed_key(key.replace("2)","Next())"))
assert not fixed_key(key+'+"_"+IntToString(-1)')
resume=f'UMSW_ResumeFade50({key},gv_icons[2],gv_panel,3,uwSlot);'
io=galaxy("WaitIO")
result=stage_fades({7:("gt_start",resume,3,{})},io)
gate=f"if (step>=3 && !UMSW_StageFade50({key},3,i,k))"
assert result.count(gate)==1
assert result.index("if (owner==7)")<result.index(gate)<result.index("UMSW_Fields(i,k,false);")
assert stage_fades({7:("gt_start","",3,{})},io)==io

vm=quickjs.Context()
install(vm,template.replace("fixed ","int ").replace("playergroup ","int "))
vm.eval("""
let uwEpoch=0, bank={}, applied=[], table=new Map(), live=100, errors=[];
const c_playerTypeUser=1,c_playerStatusActive=1,c_maxPlayers=5;
const IntToString=String,PlayerGroupSingle=p=>p,PlayerType=p=>1,PlayerStatus=p=>p===4?0:1;
const DataTableValueExists=(_,k)=>table.has(k);
const DataTableSetInt=(_,k,v)=>table.set(k,v);
const DataTableSetFixed=DataTableSetInt;
const DataTableSetString=(_,k,v)=>k.startsWith("UMS.sequence.")?table.set(k,v):errors.push([k,v]);
const DataTableGetInt=(_,k)=>table.get(k)||0,DataTableGetFixed=DataTableGetInt;
const UMS_LoadBool=k=>bank["B"+k]||false;
const UMS_LoadReal=k=>bank["F"+k]||0;
const UMS_LoadInt=k=>bank["I"+k]||0;
const UMS_GetMappedPlayer=p=>[0,3,1,4,0][p];
const UMSX_FadePayload=k=>!!bank["B"+k+"F"]===("F"+k+"F" in bank);
const UMSL48_OwnsChild=(k,id,p)=>id===live && p===7 && k==="A";
const UMSX_Fade=(id,p,d,v)=>applied.push([id,p,d,v]);
const c_triggerControlTypeImage=7,c_triggerControlTypeLabel=8;
const c_triggerControlPropertyColor=2,c_triggerControlPropertyText=3;
const c_triggerControlPropertyImage=4,c_triggerControlPropertyTooltip=5;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec="";
let writes=[],actualType=7;
const DialogControlGetType=id=>actualType;
const DataTableSetText=DataTableSetInt,DataTableSetColor=DataTableSetInt;
const DataTableGetText=(_,k)=>table.get(k),DataTableGetString=DataTableGetText,DataTableGetColor=DataTableGetText;
const UMS_LoadColor=k=>bank["C"+k],UMS_LoadText=k=>bank["NameT"+k],UMS_LoadString=k=>bank["S"+k];
const UMSX_BankKeyExists=(_,s,k)=>k in bank;
const UMSX_ControlPayload=k=>!(UMS_LoadInt(k+"Prop")&32)||("I"+k+"Prop32") in bank;
const UMSX_DialogControlSetPropertyAsColor=(id,t,p,v)=>writes.push([p,t,v]);
const UMSX_DialogControlSetPropertyAsText=UMSX_DialogControlSetPropertyAsColor;
const UMSX_DialogControlSetPropertyAsString=UMSX_DialogControlSetPropertyAsColor;
const UMSX_DialogControlSetSize=(id,p,w,h)=>writes.push([p,"size",w,h]);
const UMSX_ApplyFlags=(k,id,p,f)=>writes.push([p,"flags",f]);
const UMSX_libNtve_gf_SetDialogItemRotation=(id,v,p)=>writes.push([p,"angle",v]);
const UMSX_libNtve_gf_SetDialogItemDesaturationColor=(id,v,p)=>writes.push([p,"grayColor",v]);
const UMSX_libNtve_gf_SetDialogItemDesaturated=(id,v,p)=>writes.push([p,"gray",v]);
function must(ok){if(!ok)throw Error(JSON.stringify([applied,errors]));}
function stage(){
  for(const [k,v] of Object.entries(bank)){
    if(k[1]==="A")bank[k[0]+"WS"+k.slice(1)]=v;
    if(k.startsWith("NameTA"))bank["NameTWS"+k.slice(5)]=v;
  }
  bank.IWSAState=2;
  return UMSW_StageFade50("A",3,1,"W");
}
function load(){
  uwEpoch++; live++; applied=[];writes=[];
  bank={IAu1Flags:15,IAu2Flags:15,IAu3Flags:15,IAu1Type:8,IAu2Type:8,IAu3Type:8,BAUILive:true,IASeats48:15,BAu1F:true,FAu1F:80,FAu1left:1.75,FAu1now:15,
        BAu2F:true,FAu2F:0,BAu3F:true,FAu3F:50};
}
for(let i=0;i<100;i++){
  load();
  must(stage());bank=null;
  UMSW_ResumeFade50("A",live,8,3,1);
  UMSW_ResumeFade50("A",live-1,7,3,1);
  UMSW_ResumeFade50("A",live,7,2,1);
  must(!applied.length);
  UMSW_ResumeFade50("A",live,7,3,1);
  UMSW_ResumeFade50("A",live,7,3,1);
  must(JSON.stringify(applied)===JSON.stringify([[live,1,0,0],[live,3,0,15],[live,3,1.75,80]]));
}
load();must(stage());uwEpoch++;
UMSW_ResumeFade50("A",live,7,3,1);must(!applied.length);
load();must(stage());must(!stage());must(errors.pop()[0]==="UMS.Block");
UMSW_ResumeFade50("A",live,7,3,1);must(!applied.length);
load();delete bank.BAu1F;delete bank.FAu1F;
Object.assign(bank,{IAu1Prop:32800,IAu1Prop32:0,CAu1Prop32768:17,IAu1Gray:1,
  BAu1HasC:true,CAu1C:0,BAu1HasW:true,IAu1W:48,IAu1H:64,BAu1HasImage:true,SAu1Image:"",
  BAu1HasT:true,NameTAu1T:"",IAu1Flags:10,IAu2Prop:32,IAu2Prop32:270});
must(stage());bank=null;
UMSW_ResumeFade50("A",live,7,3,1);
must(JSON.stringify(writes)===JSON.stringify([[1,"angle",270],[1,"flags",15],[3,"angle",0],
    [3,"grayColor",17],[3,"gray",false],[3,2,0],[3,"size",48,64],[3,4,""],[3,5,""],[3,"flags",10]]));
must(JSON.stringify(applied)===JSON.stringify([[live,1,0,0]]));
load();must(stage());bank=null;
UMSW_ResumeFade50("A",live,7,3,1);
must(JSON.stringify(writes)===JSON.stringify([[1,"flags",15],[3,"flags",15]]));
load();bank.IAu1Type=9;bank.IAu2Type=9;bank.IAu3Type=9;
bank.IAu1Prop=16;bank.NameTAu1Prop16="";
must(stage());bank=null;actualType=8;
UMSW_ResumeFade50("A",live,7,3,1);must(writes[1][1]===3 && writes[1][2]==="");
load();must(stage());bank=null;
UMSW_ResumeFade50("A",live,7,3,1);must(!writes.length && errors.pop()[0]==="UMS.VerifyError");
actualType=7;
for (const damage of [{IAu1Flags:1},{IASeats48:16},{IAu1Prop:32},{IAu1Type:4}]) {
    load();Object.assign(bank,damage);
    must(!stage());must(errors.pop()[0]==="UMS.Block");
    UMSW_ResumeFade50("A",live,7,3,1);must(!writes.length && !applied.length);
}
const UMSL47_Epoch=k=>table.get(k)||0, UMSL47_ImageLive=id=>id>0;
const UMS_SaveInt=(k,v)=>bank["I"+k]=v;
const UMSX_Control=(k,id,save)=>{
  must(save);UMS_SaveInt(k+"Seats48",3);
  UMS_SaveInt(k+"u1Flags",15);UMS_SaveInt(k+"u1Type",8);
  bank["B"+k+"u1F"]=true;bank["F"+k+"u1F"]=id;
};
for(let i=0;i<100;i++){
  load();
  // Save in sparse park order, load dense frames, resume in reverse.
  for(let id of [11,22]){
    table.set("UMS47.C."+id,7);
    UMSW_PinChild50(id,"A",id,UMSW_ChildStamp50(id));
  }
  UMSW_SaveChild50(22,"W1","A");UMSW_SaveChild50(11,"W2","A");
  must(UMSW_StageFade50("A",3,1,"W1") && UMSW_StageFade50("A",3,2,"W2"));
  bank=null;
  UMSW_ResumeFade50("A",live,7,3,2);live++;
  UMSW_ResumeFade50("A",live,7,3,1);
  must(JSON.stringify(applied)===JSON.stringify([[live-1,3,0,11],[live,3,0,22]]));
  bank={};
  for(let key of ["UMS47.G.11","UMS47.DG.7","UMS48.Children.7"]){
    UMSW_PinChild50(11,"A",11,UMSW_ChildStamp50(11));
    table.set(key,UMSL47_Epoch(key)+1);
    UMSW_SaveChild50(11,"W","A");must(bank.IWSAState===1 && !bank.IWSASeats48);
  }
}
load();must(!UMSW_StageFade50("A",3,1,"missing"));must(errors.pop()[0]==="UMS.Block");
load();delete bank.FAu3F;must(!stage());
UMSW_ResumeFade50("A",live,7,3,1);must(!applied.length && errors.length===1 && errors[0][0]==="UMS.Block");
""")
print("PASS sequence fades x100 after bank disposal, seat migration, owner reuse and damaged records")

from ums_scenario.verification.sequence_fades import verify
from ums_scenario.parser.lexer import tokens

claim=f'gv_icons[2]=UMSL47_Claim({key},true,UMSL47_DialogControlLastCreated());'
claim+="uwPinnedChild50_0=gv_icons[2];uwPinnedChild50_0Stamp=UMSW_ChildStamp50(uwPinnedChild50_0);"
pin=f"UMSW_PinChild50(uwSlot,{key},uwPinnedChild50_0,uwPinnedChild50_0Stamp);"
worker="void Work(){"+claim+"if(uwPc>=3){"+resume+pin+'}DataTableSetInt(true,"UMS47.Sequence."+IntToString(gv_panel),uwEpoch);'+claim+pin+"}"
def check(body, runtime):
    return verify(list(tokens(runtime+body)),{"7":body})

assert check(worker,result)==1
for body, runtime in (
    (worker.replace("gv_icons[2]","gv_icons[3]",1), result),
    (worker.replace("gv_icons[2]","gv_icons[3]"), result),
    (worker.replace("IntToString(2)","IntToString(9)"),result.replace("IntToString(2)","IntToString(9)")),
    (worker.replace("uwPc>=3","uwPc>=1"),result),
    (worker,result.replace("step>=3","step>=4")),
    (worker,result.replace("owner==7","owner==8")),
    (worker,result.replace("mask==0","mask!=0")),
    (worker.replace(resume,""),result),
    (worker.replace(pin,"",1),result),
    (worker,result.replace("UMSW_SaveChild50(i,k,", "UMSW_SaveChild50(n,k,")),
    (worker,result.replace(",3,i,k)", ",3,n,k)")),
):
    try:
        check(body,runtime)
    except ValueError:
        continue
    raise AssertionError("Accepted damaged sequence payload route")
print("PASS packed sequence declarations, seat cache and frame routes")

# Recreated local images have no map-global ownership key. Check that the
# invocation and its parent still match before consuming any sampled fade.
vm.eval("""
const DialogControlGetDialog=id=>id===live?17:19;
errors=[];
for(let i=0;i<100;i++){
  load();
  must(stage());bank=null;
  UMSW_ResumeLocal50("A",live-1,17,3,1);
  must(!applied.length && errors.pop()[0]==="UMS.VerifyError");
  UMSW_ResumeLocal50("A",live,17,2,1);
  must(!applied.length);
  UMSW_ResumeLocal50("A",live,17,3,1);
  UMSW_ResumeLocal50("A",live,17,3,1);
  must(JSON.stringify(applied)===JSON.stringify([[live,1,0,0],[live,3,0,15],[live,3,1.75,80]]));
}
""")
print("PASS local frame fades x100 with new IDs, remapped seats and stale parent rejection")

from ums_scenario.compiler.worker import wait_worker
sequence = """
int lv_overlay;
// Actions
if (!runActions) {return true;}
DialogCreate(500,500,c_anchorCenter,0,0,true);
gv_hud=UMSL47_DialogLastCreated();
DialogSetImageVisible(gv_hud,false);
libNtve_gf_CreateDialogItemImage(DialogLastCreated(),20,20,c_anchorCenter,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
gv_icons[2]=UMSL47_DialogControlLastCreated();
Wait(0.5,c_timeGame);
libNtve_gf_CreateDialogItemImage(DialogLastCreated(),24,24,c_anchorCenter,0,0,StringToText(""),"glow.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
lv_overlay=DialogControlLastCreated();
DialogControlFadeTransparency(lv_overlay,PlayerGroupAll(),3.0,75.0);
Wait(1.0,c_timeGame);
DialogControlFadeTransparency(lv_overlay,PlayerGroupAll(),0.5,100.0);
UMSL47_DialogDestroy(gv_hud);
return true;
"""
body, count, types = wait_worker("gt_T",sequence,7)
assert not types.get("int") and count==2
assert body.count("lv_overlay=UMSL47_DialogControlLastCreated();")==2
assert "lv_overlay=uwData" not in body and "[uwSlot]=lv_overlay;" not in body
runtime = stage_fades({7:("gt_T",body,count,types)},io)
assert check(body,runtime)==1
for invalid in (body.replace("UMSW_ResumeLocal50", "UMSW_ResumeFade50"),
                body.replace("lv_overlay=UMSL47_", "lv_overlay=uwDataint1[uwSlot];lv_overlay=UMSL47_"),
                body.replace("UMSL47_DialogControlLastCreated()", "DialogControlLastCreated()")):
    try:
        check(invalid,runtime)
    except ValueError:
        continue
    raise AssertionError("Corrupt local replay accepted")
for escape in ("Other(lv_overlay);","lv_overlay=123;"):
    altered = sequence.replace(
        "UMSL47_DialogDestroy(gv_hud);","UMSL47_DialogDestroy(gv_hud);\n"+escape)
    assert "UMSW_ResumeLocal50" not in wait_worker("gt_T",altered,7)[0]
print("PASS direct local ownership and packed continuation routing")

# Repeated anonymous constructors have identical source text. Bind by AST
# operation, never by a text search or the implicit cursor at resume time.
make = next(l for l in sequence.splitlines() if '"glow.dds"' in l)
make = make.replace("DialogLastCreated()", "gv_hud")
phase = make+"\nDialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),1.0,90.0);\nWait(0.5,c_timeGame);\n"
worker_source = """
// Actions
if (!runActions) {return true;}
""" + phase*3 + make + "\n" + claim.split("uwPinnedChild50_0")[0] + """
Wait(0.5,c_timeGame);
while (true) { Wait(0.5,c_timeGame); }
return true;
"""
body,count,types = wait_worker("gt_T",worker_source,7)
assert body.count("UMSW_ResumeLocal50(")==3, body
assert body.count("UMSW_ResumeFade50(")==1
assert body.count("=UMSL47_DialogControlLastCreated();")==6
runtime = stage_fades({7:("gt_T",body,count,types)},io)
assert check(body,runtime)==4
assert not types.get("int")
print("PASS anonymous cursor controls remain distinct in companion wait frames")

from check_panel_owners import verify_item_bindings

# Both delayed cursor use and fade tracking must refer to the same constructor.
anonymous = sequence.replace("int lv_overlay;", "").replace(
    "lv_overlay=DialogControlLastCreated();", "").replace("lv_overlay", "DialogControlLastCreated()")
body, count, types = wait_worker("gt_T", anonymous, 7)
assert body.count("uwSequenceItem50=DialogControlLastCreated();") == 2
assert body.count("UMSW_ResumeLocal50(") == 1
verify_item_bindings(body, ["gv_hud"])
assert check(body, stage_fades({7: ("gt_T", body, count, types)}, io)) == 1
print("PASS delayed cursor capture and anonymous fade share a proven constructor")
