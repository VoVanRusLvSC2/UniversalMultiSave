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
resume=f'UMSW_ResumeFade50({key},gv_icons[2],gv_panel,3);'
io=galaxy("WaitIO")
result=stage_fades({7:("gt_start",resume,3,{})},io)
gate=f"if (step>=3 && !UMSW_StageFade50({key},3))"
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
function load(){
  uwEpoch++; live++; applied=[];writes=[];
  bank={IAu1Flags:15,IAu2Flags:15,IAu3Flags:15,IAu1Type:8,IAu2Type:8,IAu3Type:8,BAUILive:true,IASeats48:15,BAu1F:true,FAu1F:80,FAu1left:1.75,FAu1now:15,
        BAu2F:true,FAu2F:0,BAu3F:true,FAu3F:50};
}
for(let i=0;i<100;i++){
  load();
  must(UMSW_StageFade50("A",3));bank=null;
  UMSW_ResumeFade50("A",live,8,3);
  UMSW_ResumeFade50("A",live-1,7,3);
  UMSW_ResumeFade50("A",live,7,2);
  must(!applied.length);
  UMSW_ResumeFade50("A",live,7,3);
  UMSW_ResumeFade50("A",live,7,3);
  must(JSON.stringify(applied)===JSON.stringify([[live,1,0,0],[live,3,0,15],[live,3,1.75,80]]));
}
load();must(UMSW_StageFade50("A",3));uwEpoch++;
UMSW_ResumeFade50("A",live,7,3);must(!applied.length);
load();must(UMSW_StageFade50("A",3));must(UMSW_StageFade50("A",3));
UMSW_ResumeFade50("A",live,7,3);must(!applied.length);
load();delete bank.BAu1F;delete bank.FAu1F;
Object.assign(bank,{IAu1Prop:32800,IAu1Prop32:0,CAu1Prop32768:17,IAu1Gray:1,
  BAu1HasC:true,CAu1C:0,BAu1HasW:true,IAu1W:48,IAu1H:64,BAu1HasImage:true,SAu1Image:"",
  BAu1HasT:true,NameTAu1T:"",IAu1Flags:10,IAu2Prop:32,IAu2Prop32:270});
must(UMSW_StageFade50("A",3));bank=null;
UMSW_ResumeFade50("A",live,7,3);
must(JSON.stringify(writes)===JSON.stringify([[1,"angle",270],[1,"flags",15],[3,"angle",0],
    [3,"grayColor",17],[3,"gray",false],[3,2,0],[3,"size",48,64],[3,4,""],[3,5,""],[3,"flags",10]]));
must(JSON.stringify(applied)===JSON.stringify([[live,1,0,0]]));
load();must(UMSW_StageFade50("A",3));bank=null;
UMSW_ResumeFade50("A",live,7,3);
must(JSON.stringify(writes)===JSON.stringify([[1,"flags",15],[3,"flags",15]]));
load();bank.IAu1Type=9;bank.IAu2Type=9;bank.IAu3Type=9;
bank.IAu1Prop=16;bank.NameTAu1Prop16="";
must(UMSW_StageFade50("A",3));bank=null;actualType=8;
UMSW_ResumeFade50("A",live,7,3);must(writes[1][1]===3 && writes[1][2]==="");
load();must(UMSW_StageFade50("A",3));bank=null;
UMSW_ResumeFade50("A",live,7,3);must(!writes.length && errors.pop()[0]==="UMS.VerifyError");
actualType=7;
for (const damage of [{IAu1Flags:1},{IASeats48:16},{IAu1Prop:32},{IAu1Type:4}]) {
    load();Object.assign(bank,damage);
    must(!UMSW_StageFade50("A",3));must(errors.pop()[0]==="UMS.Block");
    UMSW_ResumeFade50("A",live,7,3);must(!writes.length && !applied.length);
}
load();delete bank.FAu3F;must(!UMSW_StageFade50("A",3));
UMSW_ResumeFade50("A",live,7,3);must(!applied.length && errors.length===1 && errors[0][0]==="UMS.Block");
""")
print("PASS sequence fades x100 after bank disposal, seat migration, owner reuse and damaged records")

from ums_scenario.verification.sequence_fades import verify
from ums_scenario.parser.lexer import tokens

claim=f'gv_icons[2]=UMSL47_Claim({key},true,UMSL47_DialogControlLastCreated());'
worker="void Work(){"+claim+"if(uwPc>=3){"+resume+'}DataTableSetInt(true,"UMS47.Sequence."+IntToString(gv_panel),uwEpoch);'+claim+"}"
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
):
    try:
        check(body,runtime)
    except ValueError:
        continue
    raise AssertionError("Accepted damaged sequence payload route")
print("PASS packed sequence declarations, seat cache and frame routes")
