// Exercise the exported frame protocol, without invoking any map action.
// Usage: node audit-frames.mjs path/to/MapScript.galaxy
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const script=fs.readFileSync(process.argv[2],'utf8').replace(/\r/g,'');
const names=['Append','Alive','Park','CheckActive','NumberFrames','LinkedSlot','ChildOwner',
    'ValidJoin','Save','Validate','Load','Enqueue','Claim'];
const bodies=names.map(name=>{
    const fn=script.match(new RegExp('^\\w+ UMSW_'+name+'\\([^]*?^}', 'm'));
    return fn?.[0]??'';
}).join('\n');
const code=bodies.replace(/^(bool|void|int) (\w+)\(([^)]*)\) \{/gm,(_,t,n,p)=>
    'function '+n+'('+p.replace(/\w+ (\w+)/g,'$1')+') {')
    .replace(/^(\s*)(int|fixed|bool|string|trigger) /gm,'$1let ');
const bank=new Map(),active=new Map();
const api={uwEpoch:0,uwOverflow:0,uwNextId:0,uwPauseSerial:0,uwCursor:0,uwFirst:0,uwLast:0,
    uwMap:[],uwLimit:[],IntToString:String,GameGetMissionTime:()=>120,UMS_FilmHandle:i=>i,
    c_cutsceneNone:0,TriggerActiveCount:t=>active.get(t)??0,TriggerGetFunction:String,
    UMSW_Fields(){},DataTableSetString:(_,k,v)=>{if(k==='UMS.Block')throw Error(v)}};
for(const [,type,size,key] of script.matchAll(/^(trigger|int|fixed|bool)\[(\d+)\] (uw\w+);/gm)){
    api[key]=Array(Number(size)).fill(type==='trigger'?null:0);
}
for(const [,id,count] of script.matchAll(/\buwLimit\[(\d+)\]\s*=\s*(\d+);/g)){
    api.uwLimit[id]=Number(count);api.uwMap[id]=Number(id);
}
// Local callbacks refresh their registered handles during preflight.
for(const [,id,handle] of script.matchAll(/\buwMap\[(\d+)\]\s*=\s*(\w+)\s*;/g)){
    api[handle]=Number(id);
}
for(const type of ['Int','Real','Bool','String']){
    api['UMS_Save'+type]=(k,x)=>bank.set(k,x);
    api['UMS_Load'+type]=k=>bank.get(k)??0;
}
vm.runInNewContext(code,api);
let tested=0,joins=0,films=0;
for(const [,number,worker] of script.matchAll(/^bool UMSW_Run(\d+)\([^;\n]*\) \{([^]*?)^}/gm)){
    const owner=Number(number);
    const sites=[...worker.matchAll(/uwSlot=UMSW_Park\((\d+),(\d+),/g)];
    assert.equal(sites.length,api.uwLimit[owner]);
    for(const [j,match] of sites.entries()){
        assert.equal(Number(match[1]),owner);
        const step=Number(match[2]);
        const site=worker.slice(match.index,sites[j+1]?.index??worker.length);
        if(site.includes('UMSW_Call(uwSlot,')){joins++;continue;}
        active.set(owner,1);
        const slot=api.UMSW_Park(owner,step,17,owner);
        assert(slot>0);
        const film=site.includes('uwFilm[uwSlot]=')?1:0;
        api.uwFilm[slot]=film;films+=film;
        assert(api.UMSW_CheckActive(false,true));
        bank.clear();
        assert(api.UMSW_Save(false,true));
        assert.equal(bank.get('UW18Count'),1);
        assert(api.UMSW_Load(false,true));
        const restored=api.UMSW_Claim(owner);
        assert(restored>0);
        assert.equal(api.uwFilm[restored],film);
        assert.equal(api.uwStep[restored],step);
        assert.equal(api.uwDeadline[restored],17);
        assert.equal(api.UMSW_Claim(owner),0);
        api.uwOwner[restored]=0;
        active.clear();tested++;
    }
}
assert(tested>0);
console.log({timed:tested-films,films,skippedJoins:joins,frameRoundTrips:tested});
