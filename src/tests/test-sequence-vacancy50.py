"""An empty sequence checkpoint may retire only the current owned family."""
import quickjs

from ums_scenario.compiler.sequence_vacancy import project,bind
from ums_scenario.compiler.sequence_fades import stage_fades
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.presentation import binding_key
from ums_scenario.parser.lexer import tokens
from ums_scenario.templates import galaxy
from ums_scenario.verification.sequence_fades import verify
from widget_vm48 import install


parent=binding_key("gv_panel","Dialog")
slot='"'+binding_key("gv_pic[i0]","Control")+'"+"_"+IntToString(1)'
claim=f'gv_panel=UMSL47_Claim("{parent}",false,UMSL47_DialogLastCreated());'
owner='void Build(){'+claim+'DataTableSetInt(true,"UMS47.Sequence."+IntToString(gv_panel),uwEpoch);'+claim+'}'
image=f'gv_pic[1]=UMSL47_Claim({slot},true,UMSL47_DialogControlLastCreated());'
image+="uwPinnedChild50_0=gv_pic[1];uwPinnedChild50_0Stamp=UMSW_ChildStamp50(uwPinnedChild50_0);"
pin=f"UMSW_PinChild50(uwSlot,{slot},uwPinnedChild50_0,uwPinnedChild50_0Stamp);"
child='void Paint(){DataTableGetInt(true,"UMS47.Sequence."+IntToString(gv_panel));'+image+(
    'if(uwPc>=2){UMSW_ResumeFade50('+slot+',gv_pic[1],gv_panel,2,uwSlot);'+pin+'}'+image+pin+'}')
workers={2:owner,3:child}
save,drop=project(workers)
assert save and drop
assert project({2:owner,3:child,4:owner})==("","")
assert project({2:owner,3:child.replace("gv_pic[1]","gv_pic[Next()]")})==("","")
assert project({2:owner.replace(parent,"A0000000000000000"),3:child})==("","")
code=galaxy("SequenceRetired50")+"\nvoid Save(){\n"+save+"}\nvoid Restore(){\n"+drop+"}"
verify_worker(code)
vm=quickjs.Context()
install(vm,code)
vm.eval("""
let gv_panel=-1,gv_pic=[-1,-1],bank={},live=0,own=0,destroyed=0;
const IntToString=String,c_invalidDialogId=-1,c_invalidDialogControlId=-1;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec="";
const UMS_SaveBool=(k,v)=>bank["B"+k]=v,UMS_LoadBool=k=>!!bank["B"+k];
const UMSX_BankKeyExists=(a,b,k)=>k in bank;
const UMSL47_Owns=(k,c,id)=>id===live && own===live && live>0;
const UMSL48_OwnsChild=(k,id,p)=>p===live && id===live+1;
const DataTableValueExists=(_,k)=>k==="UMS47.D."+live,DataTableGetBool=DataTableValueExists;
function UMSL47_DialogDestroy(id){if(id!==live)throw Error("stale");live=0;destroyed++;}
function must(ok){if(!ok)throw Error("unexpected family retirement");}
const stamp="B@keyUILive";
for(let n=1;n<=100;n++){
  bank={}; Save();
  live=gv_panel=10*n;gv_pic[1]=live+1;
  own=live;Restore();must(destroyed===n-1);
  bank[stamp]=true;Restore();must(destroyed===n-1);
  bank[stamp]=false;own=0;Restore();must(destroyed===n-1);
  own=live;Restore();Restore();
  must(destroyed===n && gv_panel===-1 && gv_pic[1]===-1);
}
bank={};Save();bank[stamp]=false;
own=live=gv_panel=55;gv_pic[1]=999;
Restore();must(destroyed===101 && gv_pic[1]===999);
bank={};Save();bank[stamp]=false;
own=live=gv_panel=88;Restore();must(destroyed===101);
""".replace("@key",parent))

records={n:("gt",body,2,{}) for n,body in workers.items()}
runtime=bind(records,stage_fades(records,galaxy("WaitIO")))
def check(s):
    return verify(list(tokens(s+owner+child)),workers)

assert check(runtime)==1
for bad in (runtime.replace("gv_pic[1]==","gv_pic[2]=="),
            runtime.replace("UMSL47_DialogDestroy(gv_panel);",""),
            runtime.replace("UMSL48_OwnsChild("+slot,"Other("+slot)):
    assert bad!=runtime
    try:
        check(bad)
    except ValueError:
        continue
    raise AssertionError("Incomplete sequence cleanup")
print("PASS sequence vacancy x100, foreign IDs, companion claims and packed cleanup")

expired = quickjs.Context()
install(expired,code)
expired.eval("""
let gv_panel=0,gv_pic=[-1,-1],bank={},entries={},dropped=0;
const IntToString=String,c_invalidDialogId=-1,c_invalidDialogControlId=-1;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec="";
const UMS_SaveBool=(k,v)=>bank["B"+k]=v,UMS_LoadBool=k=>!!bank["B"+k];
const UMSX_BankKeyExists=(a,b,k)=>k in bank;
const UMSL47_Epoch=k=>entries[k]||0;
const DataTableValueExists=(_,k)=>k in entries,DataTableGetBool=(_,k)=>!!entries[k];
const UMSL47_Owns=(k,c,id)=>id===77, UMSL48_OwnsChild=(k,id,p)=>p===77 && id===78;
function UMSL47_DialogDestroy(id){if(id!==77)throw Error("wrong owner");dropped++;}
const root="UMS47.slot.@root",item="UMS47.slot."+(@slot);
const empty="B@rootSequenceEmpty50";
function must(ok){if(!ok)throw Error("stale handle accepted");}
for(let n=0;n<100;n++){
  gv_panel=42;gv_pic[1]=43;
  entries={"UMS47.D.42":false,"UMS47.DG.42":n+1,"UMS47.C.43":42,"UMS47.G.43":n,
           [root]:42,[root+".p"]:42,[root+".d"]:n,[item]:43,[item+".p"]:42,
           [item+".c"]:n,[item+".d"]:n};
  for(let key of ["UMS47.D.42","UMS47.DG.42","UMS47.C.43","UMS47.G.43",
       root,root+".d",root+".p",item,item+".c",item+".d",item+".p"]){
    let before=entries[key];
    entries[key]=before+1;Save();must(!bank[empty]);
    entries[key]=before;
  }
  delete entries[item+".c"]; Save(); must(!bank[empty]); entries[item+".c"]=n;
  bank={};Save();must(bank[empty]);
  gv_panel=77;gv_pic[1]=78;entries["UMS47.D.77"]=true;
  Restore();must(dropped===n);
  bank["B@rootUILive"]=false;Restore();Restore();
  must(dropped===n+1 && gv_panel===-1 && gv_pic[1]===-1);
}
""".replace("@root",parent).replace("@slot",slot))
try:
    check(runtime.replace('slot+".d")+1','slot+".d")+2'))
except ValueError as exc:
    assert "generation" in str(exc)
else:
    raise AssertionError("Corrupt retired generation test accepted")
print("PASS expired panel x100, child reuse, wrong generation, missing stamps and repeated rollback")
