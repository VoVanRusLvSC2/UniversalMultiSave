"""Roll back interleaved reusable windows without losing older button identities."""
import quickjs

from ums_scenario.compiler.family_history import render
from ums_scenario.presentation import binding_key
from widget_vm48 import install, install_meter_range


vm=quickjs.Context()
vm.eval("""
let table={},bank={},live=new Map(),buttons=new Map(),seq=0,error='';
const IntToString=String,c_invalidDialogId=-1,c_triggerControlTypeButton=6,c_triggerControlTypeProgressBar=8;
function DataTableValueExists(_,k){return k in table}
function DataTableValueRemove(_,k){delete table[k]}
function DataTableGetInt(_,k){return table[k]||0}
function DataTableGetString(_,k){return table[k]||''}
function DataTableSetInt(_,k,v){table[k]=v}
function DataTableSetString(_,k,v){table[k]=v;if(k==='UMS.Block'||k==='UMS.VerifyError')error=v}
function UMS_SaveInt(k,v){bank[k]=v}
function UMS_SaveString(k,v){bank[k]=v}
function UMS_SaveBool(k,v){bank[k]=v}
function UMS_LoadInt(k){return bank[k]||0}
function UMS_LoadString(k){return bank[k]||''}
function UMS_LoadBool(k){return !!bank[k]}
function UMS_RegisterDialog(k,v){table['dialog.'+k]=v}
function UMS_RegisterControl(k,v){UMSX_Key(k,0,v)}
function UMSX_Key(k,_,v){if(v)table['UMS.key.'+k]=v;else delete table['UMS.key.'+k]}
function UMSF49_WindowRecord(k){return !!bank[k+'Live']}
function UMSF49_FixedSurface(k,id,before){return before||live.has(id)}
function UMSF49_VerifyWindow(k,id){return table['dialog.'+k]===id}
function DialogControlGetDialog(id){return buttons.get(id)?.parent}
function DialogControlGetType(id){return buttons.get(id)?.kind}
function UMSX_StockPosition47(id){if(!buttons.has(id))throw Error('missing child')}
function UMSX_Control(k,id,save){
  if(save)bank[k]=buttons.get(id).text;
  else buttons.get(id).text=bank[k]
}
function UMSX_CheckStock47(k,id){if(bank[k+'Raw48']!==buttons.get(id).kind+2||buttons.get(id).text!==bank[k])throw Error('lost text')}
function UMSF49_SeatRecord(k,id,parent,kind,before){
    return k in bank && (before||buttons.get(id).parent===parent&&buttons.get(id).kind===kind)
}
""")
install_meter_range(vm)
plans={}
for symbol in ("A","B"):
    path="gv_Window"+symbol
    key=binding_key(path,"Dialog")
    child="gv_Button"+symbol
    plans[path]=[(child,"c_triggerControlTypeButton")]
    vm.eval("""
    let @owner=-1,@child=-1;
    function UMSX_UI@key(){
        @owner=++seq;live.set(@owner,"@symbol");
        @child=++seq;buttons.set(@child,{parent:@owner,kind:6,text:""});
    }
    function UMSX_Retire@key(){
        if(buttons.get(@child).parent!==@owner)throw Error('wrong child');
        live.delete(@owner);buttons.delete(@child);@owner=-1;@child=-1;
    }
    function publish@symbol(label){
        let old=@owner;
        @owner=UMSF50_Publish("@key",old,++seq);live.set(@owner,"@symbol");
        @child=++seq;buttons.set(@child,{parent:@owner,kind:6,text:label});
    }
    function save@symbol(){bank["@keyLive"]=@owner>0}
    function check@symbol(){
        if(@owner>0&&buttons.get(@child).parent!==@owner)throw Error("broken current owner");
        if(@owner<=0&&@child>0)throw Error("future button");
    }
    """.replace("@key",key).replace("@owner",path).replace("@child",child).replace("@symbol",symbol))
for piece in render(plans):
    install(vm,piece)
vm.eval("""
function snapshot(){
    bank={};saveA();saveB();
    if(!UMSF50_FamilyHistory(0))throw Error(error);
    return bank
}
function load(b,want){
    bank=b;
    for(let phase of [1,3,2])if(!UMSF50_FamilyHistory(phase))throw Error('phase '+phase+error);
    if([...live.values()].join('')!==want||buttons.size!==live.size)throw Error('wrong order '+want);
    checkA();checkB()
}
const empty=snapshot();
publishA('first');publishB('second');
const firstPair=snapshot(),firstA=gv_ButtonA,firstB=gv_ButtonB;
publishA('third');publishB('fourth');
const abab=snapshot();
load(firstPair,'AB');
if(gv_ButtonA!==firstA||gv_ButtonB!==firstB)throw Error('wrong event recipients');
load(abab,'ABAB');
load(empty,'');
publishA('left');publishB('right');publishB('back');publishA('front');
const abba=snapshot();
for(let i=0;i<100;i++){
    const ids=[...live.keys()].slice(0,2).join();
    load(abab,'ABAB');
    if([...buttons.values()][0].text!=='first')throw Error('first label');
    load(abba,'ABBA');
    if([...buttons.values()][1].text!=='right')throw Error('second label');
    if([...live.keys()].slice(0,2).join()!==ids)throw Error('prefix');
    load(empty,'');load(abba,'ABBA')
}
const before=[...live.keys()].join();
const cell=Object.keys(bank).find(k=>k.endsWith('_C0'));
bank[cell+'Raw48']=1;
if(UMSF50_FamilyHistory(1))throw Error('wrong control type');
bank[cell+'Raw48']=8;
delete bank[cell];
if(UMSF50_FamilyHistory(1)||[...live.keys()].join()!==before)throw Error('missing control');
""")
print("PASS retained histories, child rebinding, preflight and 100 divergent rollbacks")
