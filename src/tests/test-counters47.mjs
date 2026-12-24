import {trackedSource} from "./tracked-source.mjs";
// Exercise the real Galaxy serializer and both logical counters as one unit.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

function galaxy(file, fn) {
    const source=file==='Tracked' ? trackedSource : fs.readFileSync('mod/'+file+'.galaxy','utf8');
    const body=source.match(new RegExp('^(?:void|int) '+fn+'\\([^]*?^\\}', 'm'))[0];
    return body.replace(/^(?:void|int) /,'function ')
        .replace(/\((?:bool|trigger) /,'(')
        .replace(/^    (int|string|trigger|bool) /gm,'    let ')
        .replaceAll('libA55E0401_gv_', '');
}
const trigger={exec:0,eval:3,on:true};
const other={exec:7,eval:9};
const bank=new Map();
const word=(s,i)=>s.split(' ')[i-1];
const api={
    ums_tickHeld:[],ums_tickOn:[],ums_factory:[],ums_retired:[],ums_unknown:0,ums_trackCount:1,ums_tracked:[trigger],ums_trackKeys:['event'],ums_lastRun:[0],
    ums_savedRun:[],ums_savedOn:[],ums_savedActive:[],ums_seenRun:[],
    ums_baseRun:[0],ums_baseEval:[0],ums_src:0,ums_sec:0,ums_backup:false,
    ums_put:(k,v)=>bank.set(k,v),ums_get:k=>bank.get(k),ums_int:k=>Number(bank.get(k)),
    ums_i:(s,i)=>Number(word(s,i)),ums_num:String,ums_bit:v=>v?'1':'0',StringWord:word,
    UMSX_BankKeyExists:(_,s,k)=>bank.has(k),
    TriggerGetExecCount:t=>t.exec,TriggerGetEvalCount:t=>t.eval,TriggerGetFunction:()=>'run',
    TriggerActiveCount:()=>0,TriggerEnable:(t,on)=>t.on=on,TriggerIsEnabled:t=>t.on,
};
vm.runInNewContext([galaxy('Scenario','ums_triggerIO'),galaxy('Tracked','UMSX_TriggerGetExecCount'),
    galaxy('Tracked','UMSX_TriggerGetEvalCount')].join('\n'),api);
const runs=api.UMSX_TriggerGetExecCount;
const checks=api.UMSX_TriggerGetEvalCount;
api.ums_triggerIO(true);
for(let cut=0;cut<100;cut++) {
    if(cut===50) Object.assign(trigger,{exec:0,eval:0});
    api.ums_triggerIO(false);
    assert.deepEqual([trigger.on,runs(trigger),checks(trigger)],[true,0,3]);
    assert.deepEqual([runs(other),checks(other)],[7,9]);
    trigger.eval++;
    if(trigger.on && runs(trigger)===0) { trigger.exec++; trigger.on=false; }
    assert.deepEqual([trigger.on,runs(trigger),checks(trigger)],[false,1,4]);
}
api.ums_triggerIO(true);
Object.assign(trigger,{exec:0,eval:0,on:true});
api.ums_triggerIO(false);
assert.deepEqual([trigger.on,runs(trigger),checks(trigger)],[false,1,4]);
console.log('PASS trigger enablement and logical counters through 100 rollbacks and a new session');

const enable=api.TriggerEnable;
for(const prop of ["enabled","execution count","evaluation count","binding"]){
    trigger.on=true;
    api.TriggerEnable=(t,on)=>{
        enable(t,on);
        if(prop==="enabled") t.on=!on;
        if(prop==="execution count") t.exec++;
        if(prop==="evaluation count") t.eval++;
    };
    api.TriggerGetFunction=()=>prop==="binding"?"other":"run";
    api.ums_triggerIO(false);
    assert.equal(api.ums_triggerMatches,0);
    assert.equal(api.ums_triggerIssue,"Trigger "+prop+" mismatch event");
}
api.TriggerEnable=enable;
api.TriggerGetFunction=()=>"run";
api.ums_triggerIO(false);
assert.equal(api.ums_triggerMatches,1);
assert.equal(api.ums_triggerIssue,"");
console.log("PASS trigger identity, flags and both counters read back after activation, mismatch cleared on rollback");

const savedRow=bank.get("tr_event");
for(const invalid of ["2 1 4 0 0 run","0 bad 4 0 0 run","0 1 4 -1 0 run","0 1 4 0 0 run junk"]){
    bank.set("tr_event",invalid);
    trigger.on=true;
    api.ums_triggerIO(false);
    assert.equal(trigger.on,true);
    assert.equal(api.ums_triggerIssue,"Invalid trigger record event");
}
bank.delete("tr_event");
api.ums_triggerIO(false);
assert.equal(api.ums_triggerIssue,"Trigger records found 0 / 1");
bank.set("tr_event",savedRow);
bank.delete("trN");
api.ums_triggerIO(false);
assert(api.ums_triggerIssue);
bank.set("trN","1");
api.ums_trackCount=2;
api.ums_trackKeys.push("future");
api.ums_tracked.push(other);
api.ums_triggerIO(false);
assert.equal(api.ums_triggerIssue,"");
console.log("PASS missing or malformed saved trigger rows rejected, later registrations excluded from saved count");

api.ums_trackCount=1;
api.ums_factory[0]="run";
api.ums_retired[0]=false;
api.TriggerGetFunction=t=>t.dead?null:"run";
let created=0, destroyed=0;
api.TriggerCreate=name=>{
    assert.equal(name,"run");
    created++;
    return {exec:0,eval:0,on:true};
};
api.TriggerDestroy=t=>{assert(!t.dead); t.dead=true; destroyed++;};
api.ums_triggerIO(true);
const live=bank.get("tr_event");
for(let i=0;i<100;i++){
    api.TriggerDestroy(api.ums_tracked[0]);
    api.ums_triggerIO(true);
    assert.equal(bank.get("tr_event"),"D run");
    api.ums_triggerIO(false);
    assert.equal(api.ums_triggerIssue,"");
    bank.set("tr_event",live);
    api.ums_triggerIO(false);
    assert.equal(api.ums_triggerIssue,"");
    assert.equal(created,i*2+1);
    assert.equal(runs(api.ums_tracked[0]),Number(word(live,2)));
    assert.equal(checks(api.ums_tracked[0]),Number(word(live,3)));
    api.ums_triggerIO(false);
    assert.equal(created,i*2+1);
    bank.set("tr_event","D run");
    api.ums_triggerIO(false);
    assert.equal(api.ums_triggerIssue,"");
    assert(api.ums_tracked[0].dead);
    bank.set("tr_event","D other");
    api.ums_triggerIO(false);
    assert(api.ums_triggerIssue);
    bank.set("tr_event",live);
    api.ums_triggerIO(false);
    assert.equal(api.ums_triggerIssue,"");
}
assert.equal(created,200);
assert.equal(destroyed,200);
console.log("PASS eventless handler lifecycle x100, counter rebasing, repeated loads and invalid factory rejection");
