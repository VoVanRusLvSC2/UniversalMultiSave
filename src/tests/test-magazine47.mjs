// Exercise the Galaxy count adapter, including zero, missing and ambiguous slots.
import fs from "node:fs";
import assert from "node:assert/strict";
import vm from "node:vm";

const src=fs.readFileSync("mod/Advanced.galaxy","utf8");
const body=src.match(/^void ums_magazine\([^\n]+\{[^]*?^\}/m)[0]
    .replace(/^void ums_magazine\([^\n]+/,"function ums_magazine(u,key,id,commands,save) {")
    .replace(/^(\s*)(int|string) /gm,"$1let ");
const bank=new Map();
const requests=[];
const env={
    ums_num:String,StringToInt:Number,ums_unverified:0,
    ums_get:k=>bank.get(k)??"",ums_put:(k,v)=>bank.set(k,v),
    UnitMagazineCount:(host,id)=>host[id],
    AbilityCommand:(id,index)=>({id,index}),
    UnitMagazineArm(host,{id,index},n){
        assert.equal(index,0);
        requests.push(n);
        if(!host.denied) host[id]+=n;
    },
};
vm.runInNewContext(body,env);
const host={arm:3};
const act=(save,cmds=1)=>env.ums_magazine(host,"12","arm",cmds,save);
act(false);
assert.equal(requests.length,0);
act(true);
host.arm=1;
act(false);
assert.deepEqual(requests,[2]);
for(let i=0;i<100;i++) act(false);
assert.equal(requests.length,1);
assert.equal(host.arm,3);
host.arm=0;
act(false,2);
assert.equal(requests.length,1);
assert.equal(env.ums_unverified,1);
host.denied=true;
act(false);
assert.equal(env.ums_unverified,2);
act(true);
assert.equal(bank.get("magCount12_arm"),"0");
host.arm=1;
act(false);
assert.equal(env.ums_unverified,3);
assert.equal(requests.length,2);
console.log("PASS magazine restores only missing payload, handles zero, ambiguous commands and readback failure");

const world=fs.readFileSync("mod/World.galaxy","utf8");
const hooks=["ums_keepStructures","ums_carrierBudget","ums_payloadArm","ums_rearmFlight","ums_closeFlightBudget","ums_takeFlight","ums_exactFlight","ums_payloadMove","ums_resumePayloadMove","ums_payloadAction","ums_flightBudget","ums_claimFlight","ums_targetAttack","ums_attackReference","ums_pendingAttacks","ums_flightMatches","ums_finishAttacks"].map(fn=>{
    const code=world.match(new RegExp("^(?:int|string|void|bool) "+fn+"\\([^]*?^\\}","m"))[0];
    return code.replace(/^(int|string|void|bool) /,"function ")
        .replace(/\b(unitgroup|unit|bool|int|string) (?=\w+[,)]|\w+,bool)/g,"")
        .replace(/^(\s*)(int|string|unitgroup|unit|order|abilcmd|point|bool) /gm,"$1let ");
});
const table=new Map();
const carrier={tag:33};
const flightEnv={
    c_maxPlayers:16,ums_dest:Array.from({length:16},(_,i)=>i),
    ums_kept:[null,carrier],ums_unverified:0,
    ums_num:String,ums_fix:String,ums_int:k=>Number(bank.get(k)),
    ums_i:(s,i)=>Number(s.split(" ")[i-1]),ums_get:k=>bank.get(k),
    StringWord:(s,i)=>s.split(" ")[i-1],
    DataTableSetString:(_,k,v)=>{flightEnv.report=v},
    DataTableValueExists:(_,k)=>table.has(k),DataTableGetInt:(_,k)=>table.get(k),
    DataTableSetInt:(_,k,v)=>table.set(k,v),DataTableValueRemove:(_,k)=>table.delete(k),
    UnitOrderCount:u=>u.busy?(u.next?2:1):0,UnitIsAlive:u=>!u.dead,UnitOrder:(u,i)=>i===1?u.next:u.action,
    OrderGetAbilityCommand:a=>a,OrderGetTargetType:a=>a.kind,OrderGetTargetUnit:a=>a.target,
    AbilityCommandGetAbility:a=>a.id,AbilityCommandGetCommand:a=>a.n,UnitGetOwner:u=>u.owner,
    UnitGetTag:u=>u.tag,UnitGetType:u=>u.type,UnitGetMagazine:u=>u.parent,
    c_orderTargetPoint:1,c_orderTargetUnit:2,c_orderTargetNone:0,
};
vm.runInNewContext(hooks.join("\n"),flightEnv);
const child={type:"Payload",owner:2,busy:true,parent:carrier,action:{kind:2,id:"Attack",n:1,target:{tag:69}}};
const claim=flightEnv.ums_claimFlight;
bank.set("magFlights","2");
for(const i of [1,2]) bank.set("magFlight"+i,"1 "+flightEnv.ums_payloadAction(child));
for(let cut=0;cut<100;cut++){
    flightEnv.ums_flightBudget(1,false);
    for(const delta of [{dead:true},{busy:false},{parent:{tag:34}},{owner:3},{type:"Other"},
        {action:{...child.action,id:"Run"}},{action:{...child.action,target:{tag:64}}}]){
        assert.equal(claim({...child,...delta}),false);
    }
    assert.equal(claim(child),true);
    assert.equal(claim({...child,tag:91}),true);
    assert.equal(claim({...child,tag:92}),false);
    flightEnv.ums_flightBudget(1,true);
    assert.equal(table.size,0);
}
assert.equal(flightEnv.ums_unverified,0);
flightEnv.ums_flightBudget(1,false);
flightEnv.ums_flightBudget(1,true);
assert.equal(flightEnv.ums_unverified,2);
assert.equal(table.size,0);
console.log("PASS deployed magazine identity, order, target and capacity over 100 rewinds");

const recreated={tag:88};
const issued=[];
Object.assign(flightEnv,{
 c_unitCountAll:0,c_orderQueueReplace:1,
 UnitGroupCount:g=>g.length,UnitGroupUnit:(g,i)=>g[i-1],
 UnitGroupRemove:(g,u)=>g.splice(g.indexOf(u),1),UnitGroupAdd:(g,u)=>g.push(u),
 StringFind:(text,needle)=>text.indexOf(needle)+1,ums_uid:u=>u.tag===69?2:0,
 ums_ref:i=>i===2?recreated:null,AbilityCommand:(id,n)=>({id,n}),
 OrderTargetingUnit:(cmd,target)=>({...cmd,target}),UnitOrderIsValid:(u,o)=>!u.denied,
 UnitIssueOrder:(u,o,mode)=>issued.push([u.tag,o.target.tag,mode])
});
const attack={...child,tag:40,action:{kind:2,id:"attack",n:0,target:{tag:69}}};
assert.equal(flightEnv.ums_attackReference(attack),2);
const move={kind:1,id:"move",n:0};
assert.equal(flightEnv.ums_targetAttack({...attack,next:move}),true);
for(const next of [attack.action,{...move,n:1},{...move,id:"Train"},{...move,kind:2}]) {
    assert.equal(flightEnv.ums_targetAttack({...attack,next}),false);
}
assert.equal(flightEnv.ums_attackReference(child),0);
bank.set("magFlights","1");
bank.set("magFlight1","1 "+flightEnv.ums_payloadAction(attack)+" 2");
for(const [apply,target] of [[false,{tag:71}],[true,{tag:71}],[true,null]]) {
 const other={...attack,tag:44,action:{...attack.action,target}};
 assert.equal(flightEnv.ums_attackReference(other),0);
 const candidates=[other,{...other,owner:3},{...other,parent:{tag:34}},child];
 const old=[...candidates], pending=[];
 flightEnv.ums_flightBudget(2,false);
 flightEnv.ums_pendingAttacks(candidates,old,pending,2);
 flightEnv.ums_flightBudget(2,true);
 assert.deepEqual(pending,[other]);
 assert.equal(old.length,3);
 flightEnv.ums_finishAttacks(pending,apply);
 assert.equal(table.size,0);
}
assert.deepEqual(issued,[[44,88,1],[44,88,1]]);
console.log("PASS delayed attack uses restored target only once, excludes other carriers and cleans up on failure");

Object.assign(flightEnv,{
    OrderGetTargetPoint:cmd=>cmd.point, PointGetX:p=>p.x, PointGetY:p=>p.y,
    c_orderQueueAddToEnd:2, ums_pt:(row,i)=>({x:flightEnv.ums_i(row,i),y:flightEnv.ums_i(row,i+1)}),
    OrderTargetingPoint:(cmd,point)=>({...cmd,point}),
    UnitIssueOrder:(unit,cmd,mode)=>issued.push([cmd.id,cmd.point,mode])
});
const returning={...attack,next:{...move,point:{x:5,y:7}}};
const signature=flightEnv.ums_payloadAction(returning);
assert.ok(signature.endsWith("_move_5_7"));
assert.equal(flightEnv.ums_payloadAction({...attack,next:{...move,point:null}}),"");
bank.set("magFlight1","1 "+signature+" 2 move 5 7");
const alreadyAttacking={...attack,action:{...attack.action,target:recreated}};
const pending=[];
flightEnv.ums_flightBudget(2,false);
flightEnv.ums_pendingAttacks([alreadyAttacking],[alreadyAttacking],pending,2);
flightEnv.ums_flightBudget(2,true);
issued.length=0;
flightEnv.ums_finishAttacks(pending,true);
assert.deepEqual(issued,[["move",{x:5,y:7},2]]);
assert.equal(table.size,0);
console.log("PASS restored attack retains its queued move without a duplicate attack");

const idle={...attack,busy:false};
const moving={...attack,action:{...move,point:{x:-2.25,y:0}}};
Object.assign(flightEnv,{
    ums_pos:p=>p.x+" "+p.y,
    StringWord:(s,i)=>s.split(" ")[i-1]??"",
    UnitIssueOrder(u,o,mode){
        issued.push([o.id,o.point,mode]);
        u.action={...o,kind:1};
        u.busy=true;
    }
});
const moveRow="1 Payload"+flightEnv.ums_payloadMove(moving);
assert.equal(moveRow,"1 Payload move 2 -2.25 0");
for (const invalid of [attack,returning,idle,{...moving,dead:true},{...moving,action:move}]) {
    assert.equal(flightEnv.ums_payloadMove(invalid),"");
}
issued.length=0;
for (const skip of [moving,attack,returning,{...idle,owner:3},{...idle,dead:true},{...idle,denied:true}]) {
    flightEnv.ums_resumePayloadMove(skip,moveRow);
}
for (const legacy of ["1 Payload","1 Payload move 2 -2.25"]) {
    flightEnv.ums_resumePayloadMove(idle,legacy);
}
assert.equal(issued.length,0);
for(let i=0;i<100;i++) flightEnv.ums_resumePayloadMove(idle,moveRow);
assert.deepEqual(issued,[["move",{x:-2.25,y:0},1]]);
assert.equal(flightEnv.ums_payloadAction(idle),flightEnv.ums_payloadAction(moving));
console.log("PASS idle payload resumes a saved move once, preserving live queues and legacy records");

const reserve={...attack,busy:false,tag:47,action:null};
bank.set("magFlights","2");
bank.set("magFlight1","1 "+flightEnv.ums_payloadAction(attack)+" 2");
bank.set("magFlight2","1 Payload_2_idle 0");
flightEnv.UnitIssueOrder=(u,cmd,mode)=>issued.push([u.tag,cmd.target.tag,mode]);
flightEnv.UnitOrder=(u,i)=>{assert.ok(u.busy);return i===1?u.next:u.action};
issued.length=0;
for(let i=0;i<100;i++){
    const delayed=[];
    flightEnv.ums_flightBudget(2,false);
    flightEnv.ums_exactFlight(reserve,"1 Payload slot 1 2",delayed);
    assert.deepEqual(delayed,[reserve]);
    assert.equal(claim(attack),false);
    assert.equal(claim({...reserve,tag:51}),true);
    assert.equal(claim({...reserve,tag:52}),false);
    flightEnv.ums_flightBudget(2,true);
    flightEnv.ums_finishAttacks(delayed,true);
    assert.equal(table.size,0);
}
assert.deepEqual(issued,Array(100).fill([47,88,1]));
bank.set("magFlights","1");
const fallback=[];
flightEnv.ums_flightBudget(2,false);
flightEnv.ums_pendingAttacks([reserve],[reserve],fallback,2);
assert.deepEqual(fallback,[reserve]);
flightEnv.ums_flightBudget(2,true);
flightEnv.ums_finishAttacks(fallback,true);
assert.equal(issued.length,101);
assert.equal(table.size,0);
console.log("PASS exact child reserves its saved slot before idle replacement and restored attack");

const rewindPath=[];
Object.assign(flightEnv,{
    UnitSetPosition(u,p,check){assert.equal(check,false);u.pos=p;rewindPath.push("position");},
    UnitIssueOrder(u,o,mode){
        assert.equal(mode,1);
        assert.deepEqual(u.pos,{x:4.25,y:7});
        assert.deepEqual(o.point,{x:-2.25,y:0});
        rewindPath.push("move");
        u.busy=true;
    }
});
const trip=moveRow+" slot 1 2 4.25 7";
const arrived={...idle,busy:false,pos:{x:-2.25,y:0}};
for (const skip of [{...arrived,owner:3},{...arrived,denied:true},attack,{...arrived,dead:true}]) {
    flightEnv.ums_resumePayloadMove(skip,trip);
}
assert.deepEqual(rewindPath,[]);
for(let i=0;i<100;i++) flightEnv.ums_resumePayloadMove(arrived,trip);
assert.deepEqual(rewindPath,["position","move"]);
assert.equal(arrived.parent,carrier);
console.log("PASS idle returning payload regains its starting point before movement without moving other children");

// No catalog or unit names are built into the runtime. Only a verified
// launch command can supply a replacement for a spent attached child.
let ammo=0, newChild=null, armCount=0, abilities=["ExampleLaunch"];
carrier.owner=2;
Object.assign(flightEnv,{
    ums_sameSession:true, c_gameCatalogAbil:1,
    ums_ref:i=>i===1?carrier:i===2?recreated:null,
    UnitAbilityCount:()=>abilities.length,UnitAbilityGet:(_,i)=>abilities[i-1],
    CatalogEntryIsValid:()=>true,CatalogEntryScope:()=>"CAbilArmMagazine",
    CatalogFieldValueCount:()=>1,CatalogFieldValueGet:()=>"Payload",
    UnitMagazineCount:()=>ammo,UnitMagazineLastCreated:()=>newChild,
    UnitMagazineLastCreatedGroup:()=>[newChild],
    UnitMagazineArm(host,cmd,n){
        assert.equal(host,carrier);assert.equal(cmd.id,"ExampleLaunch");assert.equal(n,1);
        armCount++;ammo++;newChild={...reserve,tag:100+armCount};
    },
    UnitSetPosition:(u,p)=>{u.pos=p},
    UnitIssueOrder(u,o,mode){issued.push([u.tag,o.target.tag,mode]);},
    UnitRemove(u){assert.equal(u,newChild);ammo--;u.dead=true;}
});
bank.set("magFlights","1");
bank.set("magFlight1","1 "+flightEnv.ums_payloadAction(attack)+" 2");
bank.set("magOrigin1","Payload 2 43 27");
function rearm(apply=true){
    const waiting=[];
    flightEnv.ums_flightBudget(2,false);
    flightEnv.ums_closeFlightBudget(waiting,2,apply);
    flightEnv.ums_finishAttacks(waiting,apply);
    assert.equal(table.size,0);
}
issued.length=0;
rearm(false);
abilities.push("SecondLauncher");
rearm();
abilities.pop();
carrier.owner=9;
rearm();
carrier.owner=2;
recreated.dead=true;
rearm();
recreated.dead=false;
assert.equal(armCount,0);
flightEnv.UnitOrderIsValid=()=>false;
rearm();
assert.equal(newChild.dead,true);
assert.equal(ammo,0);
assert.equal(issued.length,0);
flightEnv.UnitOrderIsValid=()=>true;
rearm();
assert.deepEqual(newChild.pos,{x:43,y:27});
assert.equal(newChild.parent,carrier);
assert.deepEqual(issued,[[102,88,1]]);
for(let i=0;i<100;i++)rearm();
assert.equal(armCount,2);
assert.equal(issued.length,1);
console.log("PASS missing payload rearm requires unambiguous owner, launcher and target and cannot multiply ammunition");

for (const same of [true,false]){
    flightEnv.ums_sameSession=same;
    flightEnv.ums_kept[1]=same?null:{tag:777};
    ammo=0;
    const before=armCount;
    if(same) flightEnv.ums_flightBudget(2,false);
    const queue=[];
    flightEnv.ums_closeFlightBudget(queue,2,true);
    assert.deepEqual(queue,[newChild]);
    flightEnv.ums_finishAttacks(queue,true);
    assert.equal(armCount,before+1);
    assert.equal(issued.at(-1)[1],88);
    assert.equal(table.size,0);
    flightEnv.ums_closeFlightBudget([],2,true);
    assert.equal(armCount,before+1);
    assert.equal(table.size,0);
}
console.log("PASS newly spawned carriers use restored indices across matches, never a previous session tag");

// The action token uses the old owner, but a rebuilt carrier belongs to
// the destination seat. A host whose owner does not match must stay untouched.
{
 const before=armCount;
 const oldOwner=reserve.owner;
 const prevArm=flightEnv.UnitMagazineArm;
 flightEnv.ums_dest[2]=9;
 flightEnv.ums_dest[9]=2;
 flightEnv.ums_sameSession=false;
 flightEnv.UnitMagazineArm=(...args)=>{prevArm(...args);newChild.owner=carrier.owner};
 ammo=0;
 const queue=[];
 flightEnv.ums_closeFlightBudget(queue,2,true);
 assert.equal(armCount,before,"original owner no longer owns this carrier");
 carrier.owner=9;
 flightEnv.ums_closeFlightBudget(queue,2,true);
 assert.equal(armCount,before+1);
 assert.deepEqual(queue,[newChild]);
 assert.equal(newChild.owner,9);
 assert.equal(newChild.parent,carrier);
 flightEnv.ums_finishAttacks(queue,true);
 assert.equal(table.size,0);
 flightEnv.ums_dest[2]=2;
 flightEnv.ums_dest[9]=9;
 carrier.owner=oldOwner;
 flightEnv.UnitMagazineArm=prevArm;
}
console.log("PASS restored payload uses the destination owner and rejects a stale original seat");

const rewindChild={...alreadyAttacking,tag:201};
const redirect="UMS.redirect.201";
const savedOrder="1 "+signature+" 2";
const orders=[];
flightEnv.UnitIssueOrder=(u,cmd,mode)=>{
    orders.push(cmd.id);
    if(mode===1){u.action={...cmd,kind:2};u.next=null;}
    else u.next={...cmd,kind:1};
};
function redirectOnce(row) {
    table.set(redirect,1);
    bank.set("magFlight1",row);
    flightEnv.ums_finishAttacks([rewindChild],true);
    assert.ok(!table.has(redirect));
}
const priorFailures=flightEnv.ums_unverified;
for(let i=0;i<100;i++) {
    rewindChild.next={...move,point:{x:999,y:7}};
    orders.length=0;
    redirectOnce(savedOrder+" move 5 7");
    redirectOnce(savedOrder+" move 5 7");
    assert.deepEqual(orders,["attack","move"]);
    assert.deepEqual(rewindChild.next.point,{x:5,y:7});
    redirectOnce(savedOrder);
    assert.equal(rewindChild.next,null);
    assert.deepEqual(orders,["attack","move","attack"]);
}
assert.equal(flightEnv.ums_unverified,priorFailures);
flightEnv.UnitIssueOrder=()=>{};
redirectOnce(savedOrder+" move 5 7");
assert.equal(flightEnv.ums_unverified,priorFailures+1);
console.log("PASS stale queued moves replaced, cleared and read back for 100 rewinds, ignored orders reported");

// A rearmed child may already have acquired the restored target. The native
// can reject a second attack command even though the current one is correct.
flightEnv.ums_sameSession=true;
flightEnv.ums_kept[1]=carrier;
const originalArm=flightEnv.UnitMagazineArm;
let acquired=alreadyAttacking;
flightEnv.UnitMagazineArm=(...args)=>{
    originalArm(...args);
    Object.assign(newChild,acquired,{tag:armCount+300});
};
flightEnv.UnitOrderIsValid=()=>false;
flightEnv.UnitIssueOrder=()=>assert.fail("duplicated an already active attack");
const beforeAuto=flightEnv.ums_unverified;
for(let i=0;i<100;i++){
    ammo=0;
    bank.set("magFlight1",savedOrder);
    rearm();
    assert.equal(ammo,1);
    assert(!newChild.dead);
    assert.deepEqual(newChild.pos,{x:43,y:27});
    assert.equal(newChild.action.target,recreated);
    assert.equal(flightEnv.ums_unverified,beforeAuto);
}
ammo=0;
acquired=attack;
rearm();
assert.equal(ammo,0);
assert(newChild.dead);
assert.equal(flightEnv.ums_unverified,beforeAuto+1);
console.log("PASS rearmed payload keeps the exact acquired attack x100, foreign victim still rejected");

ammo=0;
bank.set("magFlight1",savedOrder+" move 5 7");
acquired={...alreadyAttacking,next:{...move,point:{x:5,y:7}}};
rearm();
assert.equal(ammo,1);
assert.deepEqual(newChild.next.point,{x:5,y:7});
ammo=0;
acquired={...alreadyAttacking,next:{...move,point:{x:9,y:7}}};
rearm();
assert.equal(ammo,0);
assert(newChild.dead);
assert.equal(flightEnv.ums_unverified,beforeAuto+2);
console.log("PASS rearmed queued movement must agree with the captured destination");

// A new session cannot use a magChild tag. The original owner, type and
// retained launcher still have to match, and each idle slot is consumed once.
{
    const saved=new Map([["magFlights","2"],["magFlight1","1 Payload_2_idle 0"],["magFlight2","1 Payload_2_idle 0"]]);
    const launcher={tag:47,type:"Host",owner:2};
    Object.assign(flightEnv,{
        ums_sameSession:false,ums_unverified:0,ums_kept:[],ums_bagStart:[],
        c_unitAttributeStructure:1,UnitTypeTestAttribute:()=>false,UnitGroupEmpty:()=>[],
        ums_existing:()=>launcher,ums_ref:()=>launcher,ums_record:()=>"Host 2 0 0 0 0 0",
        ums_int:k=>Number(saved.get(k)),ums_get:k=>{assert.ok(saved.has(k),k);return saved.get(k)}
    });
    for(let i=0;i<100;i++){
        const base={parent:launcher,type:"Payload",owner:2};
        const excluded=[{...base},{...base,owner:3},{...base,type:"Other"},{...base,dead:true},
            {...base,busy:true},{...base,parent:{tag:50}},{...base,parent:null}];
        const old=[launcher,...excluded,{...base,tag:101},{...base,tag:102}];
        const pending=[];
        flightEnv.ums_keepStructures(old,1,pending);
        assert.deepEqual(old,excluded);
        assert.deepEqual(pending,[]);
        flightEnv.ums_closeFlightBudget(pending,1,i%2===0);
        assert.equal(table.size,0);
        assert.equal(flightEnv.ums_unverified,0);
    }
}
console.log("PASS fresh session keeps only matching idle payload within quota across 100 loads and aborts");
