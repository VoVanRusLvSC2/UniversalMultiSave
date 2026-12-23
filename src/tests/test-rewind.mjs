// Execute the mod's objective save and restore function against a small objective registry.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';

const body = fs.readFileSync('mod/Registry.galaxy','utf8')
    .match(/^int ums_goalIO\([^]*?^}/m)[0]
    .replace(/^int ums_goalIO.*$/m, 'function ums_goalIO(id,k,save,owned) {')
    .replace(/^    (int|string|playergroup) /gm, '    let ');
const bank = new Map(), goals = new Map();
let serial = 0;
const api = {
    c_maxPlayers: 4, ums_src: null, ums_sec: '', ums_dest: [0,2,1,3], ums_goalOK: 0, ums_goalCount: 0,
    ums_num: String, ums_bit: b=>String(Number(b)), ums_i:(s,i)=>Number(s.split(' ')[i-1]),
    ums_put:(k,v)=>bank.set(k,v), ums_get:k=>bank.get(k)??'',
    UMSX_BankValueSetFromText:(_,s,k,v)=>bank.set(k,v),
    UMSX_BankValueGetAsText:(_,s,k)=>bank.get(k),
    PlayerGroupEmpty:()=>new Set(), PlayerGroupHasPlayer:(g,p)=>g.has(p),
    PlayerGroupAdd:(g,p)=>g.add(p), PlayerGroupSingle:p=>p,
    ObjectiveCreate(Name,Description,State,Primary) {
        goals.set(++serial, {Name,Description,State,Primary,Priority:3,PlayerGroup:new Set([1]),visible:new Set([1])});
        return serial;
    },
    ObjectiveDestroy:id=>goals.delete(id),
    ObjectiveVisible:(id,p)=>goals.get(id).visible.has(p),
    ObjectiveShow:(id,p,b)=>goals.get(id).visible[b?'add':'delete'](p)
};
for(const prop of ['Name','Description','State','Primary','Priority','PlayerGroup']){
    api['ObjectiveGet'+prop]=id=>goals.get(id)[prop];
    api['ObjectiveSet'+prop]=(id,v)=>goals.get(id)[prop]=v;
}
vm.runInNewContext(body,api);
let id=api.ObjectiveCreate('Crystals 1/2','One left',1,true);
api.ums_goalIO(id,'main',true,true);
api.ums_goalIO(0,'future',true,true);
for(let i=0;i<20;i++){
    Object.assign(goals.get(id),{Name:'Crystals 2/2',Description:'Complete',State:2,Priority:0});
    if(i%2){api.ObjectiveDestroy(id);id=0;}
    const future=api.ObjectiveCreate('Next','New goal',1,true);
    assert.equal(api.ums_goalIO(future,'future',false,true),0);
    id=api.ums_goalIO(id,'main',false,true);
    assert.equal(goals.size,1);
    assert.deepEqual(goals.get(id),{Name:'Crystals 1/2',Description:'One left',State:1,Primary:true,
        Priority:3,PlayerGroup:new Set([2]),visible:new Set([2])});
}
assert.equal(api.ums_goalOK,20);
console.log('PASS 20 objective rewinds, missing or reused crystal goal, future goal removed, audience remapped');

const shared=api.ObjectiveCreate("","Shared",0,false);
api.ums_goalIO(shared,"borrowed",true,false);
for(let cut=0;cut<100;cut++){
    Object.assign(goals.get(shared),{Name:"Future",Description:"",State:2,Primary:true,
        Priority:0,PlayerGroup:new Set([3]),visible:new Set([3])});
    assert.equal(api.ums_goalIO(shared,"borrowed",false,false),shared);
    assert.deepEqual(goals.get(shared),{Name:"",Description:"Shared",State:0,Primary:false,
        Priority:3,PlayerGroup:new Set([2]),visible:new Set([2])});
}
assert.equal(api.ums_goalIO(shared,"future",false,false),shared);
assert.equal(api.ums_goalIO(0,"borrowed",false,false),0);
assert.equal(goals.size,2);
console.log("PASS borrowed objective fields x100, no deletion or creation through aliases");
