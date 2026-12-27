import {trackedSource} from "./tracked-source.mjs";
// Execute the actual Expanded property pass with per-seat edits between script writes.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const src=trackedSource;
const bank=new Map(),table=new Map(),live=new Map();
let denied=false;
const context={
  c_triggerControlTypeSlider:8,c_triggerControlTypeProgressBar:9,c_triggerControlTypeCheckBox:6,
  c_triggerControlTypeButton:1,c_triggerControlTypeLabel:2,c_triggerControlTypeImage:3,
  c_triggerControlTypeListBox:4,c_triggerControlTypePulldown:5,c_triggerControlTypeEditBox:7,c_triggerControlPropertyEditText:12,
  DialogControlGetType:()=>7,IntToString:String,
  DataTableValueExists:(_,k)=>table.has(k),DataTableGetInt:(_,k)=>table.get(k)??0,
  DataTableGetString:(_,k)=>table.get(k)??'',DataTableSetString:(_,k,v)=>table.set(k,v),
  UMS_SaveInt:(k,v)=>bank.set("I"+k,v),UMS_LoadInt:k=>bank.get("I"+k)??0,
  UMS_SaveString:(k,v)=>bank.set("S"+k,v),UMS_LoadString:k=>bank.get("S"+k)??"",
  UMSX_BankKeyExists:(_,s,k)=>bank.has(k),libA55E0401_gv_ums_src:1,libA55E0401_gv_ums_sec:2,
  DialogControlGetPropertyAsString:(id,prop,p)=>{
     assert(!table.has('UMS.xml.'+id),'unsafe XML read');
     assert.equal(prop,12);
     return live.get(id+'.'+p)??'';
  },
  UMSX_DialogControlSetPropertyAsString:(id,prop,pg,value)=>{
    assert.equal(prop,12);
    if (!denied) live.set(id+'.'+pg[0],value);
  }
};
for (const name of ['UMSX_StandardControl','UMSX_Properties']){
  const raw=src.match(new RegExp('^\\w+ '+name+'\\([^]*?^}', 'm'))[0];
  const code=raw.replace(/^\w+ (\w+)\(([^)]*)\)/,(_,n,a)=>'function '+n+'('+a.replace(/\w+ (\w+)/g,'$1')+')')
     .replace(/^(\s*)(int|fixed|bool|string) /gm,'$1let ');
  vm.runInNewContext(code,context);
}
function io(id,p,save,key){
  context.UMSX_Properties(key,'UMS.ui.'+id+'.'+p,id,p,[p],save);
}
for (const p of [1,2,3]){
  const m='UMS.ui.10.'+p+'Prop';
  if(p!==3){
    table.set(m,128);
    table.set(m+'128','old script text');
  }
  live.set('10.'+p,['','first edit','','Текст после ввода'][p]);
  io(10,p,true,'s'+p);
  assert.equal(bank.get('Ss'+p+'Prop128'),live.get('10.'+p));
}
for(let n=0;n<100;n++){
  for (const p of [1,2,3]){
    const seat=p%3+1;
    live.set('20.'+seat,'future');
    io(20,seat,false,'s'+p);
    assert.equal(live.get('20.'+seat),live.get('10.'+p));
    assert(!table.has('UMS.VerifyError'));
  }
}
table.set('UMS.xml.30','Opaque');
table.set('UMS.ui.30.1Prop',128);
table.set('UMS.ui.30.1Prop128','explicit');
io(30,1,true,'xml');
io(30,1,false,'xml');
assert.equal(live.get('30.1'),'explicit');
denied=true;
live.set('20.1','future');
io(20,1,false,'s1');
assert.match(table.get('UMS.VerifyError'),/s1.*P1/);
table.delete('UMS.VerifyError');
denied=false;
bank.delete('Ss1Prop128');
io(20,1,false,'s1');
assert.equal(live.get('20.1'),'future');
assert.match(table.get('UMS.VerifyError'),/s1.*P1/);
console.log('PASS live edit box x100, script default, no setter, clearing, seat change, XML guard, damaged bank and denied write');

// Feed the real capture keys into the shared alias verifier, including a cleared seat.
const graph=fs.readFileSync(new URL('../ums_scenario/galaxy/GraphControl49.galaxy',import.meta.url),'utf8');
// Select each function by its own boundary so adding an unrelated helper
// between these definitions cannot feed a second Galaxy declaration to JS.
const shared=graph.match(/^bool UMSF49_SharedEdit\([^]*?^}/m)[0];
Object.assign(context,{
  c_maxPlayers:4, c_playerTypeUser:1,c_playerStatusActive:1,
  PlayerType:()=>1,PlayerStatus:()=>1,UMS_GetMappedPlayer:p=>p%3+1,
  DialogControlGetDialog:()=>100,UMSF49_SeatRecord:()=>true
});
vm.runInNewContext(shared.replace(/^bool UMSF49_SharedEdit[^)]*\)/,'function UMSF49_SharedEdit(key,id,before)')
  .replace(/^(\s*)(int|string) /gm,'$1let '),context);
const registered=graph.match(/^bool UMSF49_Registered\([^]*?^}/m)[0];
context.UMS_LoadBool=k=>bank.get('B'+k)===1;
vm.runInNewContext(registered.replace(/^bool UMSF49_Registered[^)]*\)/,'function UMSF49_Registered(key,id,parent,kind,before)')
  .replace(/^(\s*)int /gm,'$1let '),context);
bank.set('IgroupSlot47',2);
bank.set('BgroupUILive',1);
bank.set('IgroupSeats48',15);
for(let n=0;n<100;n++){
  for(const p of [1,2,3]){
    io(10,p,true,'groupu'+p);
    live.set('20.'+(p%3+1),'later edit');
  }
  assert(context.UMSF49_SharedEdit('group',0,true));
  assert(!context.UMSF49_SharedEdit('group',20,false));
  for(const p of [1,2,3]) io(20,p%3+1,false,'groupu'+p);
  assert(context.UMSF49_SharedEdit('group',20,false));
  assert(context.UMSF49_Registered('group',0,0,7,true));
  assert(context.UMSF49_Registered('group',20,100,7,false));
  assert(!context.UMSF49_Registered('group',20,101,7,false));
}
assert.equal(bank.get('Sgroupu2Prop128'),'');
bank.delete('Sgroupu2Prop128');
assert(!context.UMSF49_Registered('group',0,0,7,true));
assert(!context.UMSF49_SharedEdit('group',0,true));
assert.match(table.get('UMS.Block'),/groupu2/);
console.log('PASS shared edit verifier consumes actual capture keys and detects absent empty text');
