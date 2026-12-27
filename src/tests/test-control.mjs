import {trackedSource} from "./tracked-source.mjs";
// Run the actual map control serializer. Swapping the players changes the destination
// of their controls. No geometry read may use the unsupported integer property API.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
const body=fs.readFileSync('mod/Presentation.galaxy','utf8').match(/^void ums_controlIO[^]*?^}/m)[0]
 .replace('void ums_controlIO(int id,string key,bool save)','function ums_controlIO(id,key,save)')
 .replace(/^    (int|string|playergroup|bool|fixed) /gm,'    let ');
const bank={},results={};
const word=(s,i)=>s.split(' ')[i-1]??'';
const api={StringLength:s=>s.length,StringSub:(s,a,b)=>s.slice(a-1,b),UMS_LoadInt:()=>0,UMSX_ListPayload:()=>true,UMSX_ListRows:()=>{},c_maxPlayers:5,ums_dest:[0,1,2,3,4],ums_controlsApplied:0,ums_src:bank,ums_sec:'here',
 ums_human:p=>p===1||p===4,ums_num:String,ums_bit:Number,ums_fix:String,ums_put:(k,v)=>bank[k]=v,
 ums_get:k=>bank[k]??'',ums_int:k=>Number(bank[k]),ums_i:(s,i)=>Number(word(s,i)),ums_f:(s,i)=>Number(word(s,i)),
 StringWord:word,PlayerGroupSingle:p=>p,UMSX_BankKeyExists:(_,s,k)=>k in bank,
 UMSX_BankValueSetFromText:(_,s,k,v)=>bank[k]=v,UMSX_BankValueGetAsText:(_,s,k)=>bank[k],
 DialogControlGetType:id=>id,DialogControlIsVisible:(id,p)=>p===1,DialogControlIsEnabled:(id,p)=>p===4,
 DialogControlGetWidth:()=>180,DialogControlGetHeight:()=>36,DialogControlGetAnchor:()=>7,
 DialogControlGetOffsetX:(id,p)=>-10*p,DialogControlGetOffsetY:()=>15,DialogControlGetRelativeControl:()=>0,
 DialogControlIsFullDialog:()=>false,DialogControlGetSelectedItem:(id,p)=>results[id+"i"+p]??(p<=3?p:0),DialogControlGetItemCount:()=>3,
 DialogControlSetVisible:(id,p,x)=>results[id+'v'+p]=x,DialogControlSetEnabled:(id,p,x)=>results[id+'e'+p]=x,
 DialogControlSetSize:(id,p,w,h)=>results[id+'s'+p]=[w,h],
 DialogControlSetPosition:(id,p,a,x,y)=>results[id+'p'+p]=[a,x,y],
 DialogControlSelectItem:(id,p,n)=>results[id+'i'+p]=n,DialogControlClearSelectedItem:(id,p)=>results[id+'i'+p]=0};
const types=['Button','Label','EditBox','Image','Slider','ProgressBar','ListBox','Pulldown','CheckBox'];
types.forEach((v,i)=>api['c_triggerControlType'+v]=i+1);
for(const [kind,property,initial] of [['Text','Text','Hero'],['String','Image','Icon.dds'],['Fixed','Value',0.75],['Bool','Checked',true]]){
 api['c_triggerControlProperty'+property]=kind;
 api['DialogControlGetPropertyAs'+kind]=(id,k,p)=>{assert.equal(k,kind);return initial};
 api['DialogControlSetPropertyAs'+kind]=(id,k,p,x)=>{assert.equal(k,kind);assert.equal(x,initial);results[id+'t'+p]=kind};
}
api.DialogControlGetPropertyAsString=id=>{assert.equal(id,api.c_triggerControlTypeEditBox);return 'Icon.dds'};
api.DataTableValueExists=(_,k)=>k==='UMS.ui.1.1Prop16'||/^UMS\.ui\.\d+\.\d+[VE]$/.test(k);
api.DataTableGetText=(_,k)=>{assert.equal(k,'UMS.ui.1.1Prop16');return 'Hero'};
api.DialogControlGetPropertyAsText=()=>assert.fail('Uninitialized text must never be queried');
api.UMSX_DialogControlSetPropertyAsText=api.DialogControlSetPropertyAsText;
api.IntToString=String;
api.FixedToString=(v,d)=>v.toFixed(d);
api.StringToFixed=Number;
api.StringFind=(s,c)=>s.indexOf(c)+1;
api.UMSX_DialogControlSetPropertyAsFixed=api.DialogControlSetPropertyAsFixed;
api.BoolToInt=Number;
api.c_triggerControlPropertyEditText='String';
for(const name of ['GetWidth','GetHeight','GetRelativeControl','GetRelativeAnchor','IsFullDialog']) api['DialogControl'+name]=()=>assert.fail(name);
api.UMSX_DialogControlSetVisible=api.DialogControlSetVisible;
api.UMSX_SeatFlags=()=>{};
api.UMSX_DialogControlSetEnabled=api.DialogControlSetEnabled;
api.DialogControlIsVisible=(id,p)=>results[id+'v'+p]??(p===1);
api.DialogControlIsEnabled=(id,p)=>results[id+'e'+p]??(p===4);
api.DataTableGetString=()=>'';
api.DataTableSetString=(_,k,v)=>assert.fail(v);
const source=trackedSource;
for(const f of source.matchAll(/^(?:void|bool|int|string) (UMSX_(?:StandardControl|UIFlags|ApplyFlags|Mismatch|RangeRow|RangeValid|RangeNumber|ApplyRange))\(([^)]*)\) \{([^]*?)^}/gm)){
 const args=f[2].replace(/\w+ (\w+)/g,'$1');
 vm.runInNewContext('function '+f[1]+'('+args+'){'+f[3].replace(/^(\s*)(int|string|playergroup|bool|fixed) /gm,'$1let ')+'}',api);
}
// A native range setter can clamp each boundary to the other boundary.
api.c_triggerControlPropertyMinValue='low';
api.c_triggerControlPropertyMaxValue='high';
const prevExists=api.DataTableValueExists;
let known=6,ignored=false;
api.DataTableValueExists=(g,k)=>k.endsWith('Prop')||prevExists(g,k);
api.DataTableGetInt=()=>known;
const values={1:{low:0,high:1,Fixed:0.75},4:{low:0,high:1,Fixed:0.75}};
api.DialogControlGetPropertyAsFixed=(id,k,p)=>{
 assert(k in values[p]);
 return values[p][k];
};
api.UMSX_DialogControlSetPropertyAsFixed=api.DialogControlSetPropertyAsFixed=(id,k,p,value)=>{
 if(ignored)return;
 if(k==='Fixed')results[id+'t'+p]='Fixed';
 const row=values[p];
 if(k==='low')row.low=Math.min(value,row.high);
 else if(k==='high')row.high=Math.max(value,row.low);
 row.Fixed=Math.min(row.high,Math.max(row.low,k==='Fixed'?value:row.Fixed));
};
vm.runInNewContext(body,api);
for(let id=1;id<=types.length;id++)api.ums_controlIO(id,'choice'+id,true);
api.ums_dest=[0,4,2,3,1];
for(let n=0;n<20;n++){
 for(let id=1;id<=types.length;id++){
  api.ums_controlIO(id,'choice'+id,false);
  assert.equal(results[id+'v4'],true);
  assert.equal(results[id+'e1'],true);
  assert.equal(results[id+'v1'],false);
  assert.equal(results[id+'e4'],false);
  assert(!(id+'s1' in results));
  assert(!(id+'p1' in results));
  assert(!(id+'p2' in results));
 }
}
assert.equal(results['7i1'],0);
assert.equal(results['8i4'],1);
assert.equal(results['1t4'],'Text');
assert.equal(results['2t4'],undefined);
assert.equal(results['1t1'],undefined);
assert.equal(results['4t1'],undefined);
assert.equal(results['6t1'],'Fixed');
assert.equal(results['9t4'],'Bool');
api.ums_controlIO(4,'choice1',false);
assert.equal(api.ums_controlsApplied,180);
api.DialogControlGetSelectedItem=(id,p)=>p;
api.ums_controlIO(7,"invalid",true);
api.DialogControlGetSelectedItem=(id,p)=>results[id+"i"+p]??0;
assert.throws(()=>api.ums_controlIO(7,"invalid",false),/Selected item expected 4 got 0/);
assert.equal(results["7i1"],0);
api.DialogControlSelectItem=()=>{};
results["7i4"]=2;
assert.throws(()=>api.ums_controlIO(7,"choice7",false),/Selected item expected 1 got 2/);
console.log('PASS nine control types across 20 restores, player remap, list bounds, incompatible handle rejection');

// A successful setter call does not prove that the mapped seat changed.
const checkbox = api.c_triggerControlTypeCheckBox;
const checked = {1:false,4:true};
api.DialogControlGetPropertyAsBool=(id,k,p)=>checked[p];
api.DialogControlSetPropertyAsBool=(id,k,p,value)=>{checked[p]=value};
api.ums_controlIO(checkbox,"flags",true);
api.ums_controlIO(checkbox,"flags",false);
assert.deepEqual(checked,{1:true,4:false});
// Changing a second seat must not allow the first one to be painted.
assert.equal(Number(bank.UISeats48flags),19);
const snapshot={...bank};
for(const [key,value,message] of [
 ["flags_4",undefined,/Invalid control roster flags/],
 ["flags_4","15 0 0",/Invalid checkbox flags_4 P1/],
 ["flags_4","9 0 0 1",/Invalid control flags flags_4/],
 ["UISeats48flags","0",/Invalid control roster flags/],
 ["UISeats48flags","3",/Invalid control roster flags/],
 ["UISeats48flags","51",/Invalid control roster flags/],
]){
 if(value===undefined)delete bank[key];else bank[key]=value;
 checked[4]=true;
 results[checkbox+"v4"]=false;
 const count=api.ums_controlsApplied;
 assert.throws(()=>api.ums_controlIO(checkbox,"flags",false),message);
 assert.equal(checked[4],true);
 assert.equal(results[checkbox+"v4"],false);
 assert.equal(api.ums_controlsApplied,count);
 Object.assign(bank,snapshot);
}
delete bank.UISeats48flags;
api.ums_controlIO(checkbox,"flags",false);
assert.deepEqual(checked,{1:true,4:false});
Object.assign(bank,snapshot);
delete bank.editchoice3_4;
assert.throws(()=>api.ums_controlIO(3,"choice3",false),/Missing edit text choice3_4/);
Object.assign(bank,snapshot);
console.log("PASS direct UI rejects lost seats, invalid flags and absent edit payload before writes, legacy roster optional");
api.DialogControlSetPropertyAsBool=()=>{};
checked[4]=true;
assert.throws(()=>api.ums_controlIO(checkbox,"flags",false),/flags_1 P4 Checked expected 0 got 1/);
checked[4]=false;
checked[1]=false;
assert.throws(()=>api.ums_controlIO(checkbox,"flags",false),/flags_4 P1 Checked expected 1 got 0/);
bank.flags_1="15 0 0";
assert.throws(()=>api.ums_controlIO(checkbox,"flags",false),/Invalid checkbox flags_1 P4/);
console.log("PASS checkbox readback catches ignored writes on either mapped seat and missing value");

for(const id of [5,6]){
 for(let i=0;i<100;i++){
  const first={low:-9,high:0,Fixed:i%2?-1.5:0},fourth={low:100,high:140,Fixed:123.75};
  values[1]={...first}; values[4]={...fourth};
  api.ums_controlIO(id,'numeric',true);
  api.ums_controlIO(id,'numeric',false);
  assert.deepEqual(values[4],first);
  assert.deepEqual(values[1],fourth);
 }
}
console.log("PASS registry slider and progress range readback across disjoint mapped seats x200");

const intact=bank.numeric_4;
for(const changed of ['15 48 0 0','15 48 0 0 14 0','15 48 0 0 11 0 0',
                      '15 48 0 0.00000 14 2.00000 1.00000',intact.replace('123.75000','oops')]){
 bank.numeric_4=changed;
 results['6v4']=false;
 assert.throws(()=>api.ums_controlIO(6,'numeric',false),/Invalid numeric control numeric_4/);
 assert.equal(results['6v4'],false);
}
bank.numeric_4=intact;
ignored=true;
values[4].Fixed=-2;
assert.throws(()=>api.ums_controlIO(6,'numeric',false),/Progress mismatch numeric_1 P4/);
bank.numeric='5';
assert.throws(()=>api.ums_controlIO(5,'numeric',false),/Slider mismatch numeric_1 P4/);
ignored=false;
for(known of [0,2,4]){
 values[1]={low:0,high:100,Fixed:20};
 values[4]={low:0,high:100,Fixed:80};
 api.ums_controlIO(5,'numeric',true);
 assert.equal(word(bank.numeric_1,5),'14');
 api.ums_controlIO(5,'numeric',false);
 assert.equal(values[1].Fixed,80);
 assert.equal(values[4].Fixed,20);
}
known=0;
bank.numeric_1="15 0 0 20";
bank.numeric_4="11 0 0 35";
api.ums_controlIO(5,'numeric',false);
assert.equal(values[1].Fixed,35);
const edit={1:"",4:"тест"};
api.DialogControlGetPropertyAsString=(id,k,p)=>edit[p];
api.DialogControlSetPropertyAsString=(id,k,p,v)=>{edit[p]=v};
api.ums_controlIO(3,'edit',true);
api.ums_controlIO(3,'edit',false);
assert.deepEqual(edit,{1:"тест",4:""});
edit[1]="lost";
api.DialogControlSetPropertyAsString=()=>{};
assert.throws(()=>api.ums_controlIO(3,'edit',false),/Edit text mismatch edit_4 P1/);
console.log("PASS missing range columns, ignored numeric and edit writes, one-sided bounds, legacy value and cleared edit");
