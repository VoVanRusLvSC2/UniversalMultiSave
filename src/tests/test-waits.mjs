// Execute the actual generated workers. Generator yields simulate suspended Galaxy threads.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import vm from 'node:vm';
import {compare, world} from '../labs/world-sample.mjs';
const fixture=`
    // Variable Declarations
    int lv_i;
    // Variable Initialization
    // Actions
    if (!runActions) {
        return true;
    }
    Reward(EventPlayer(),-1);
    if (choose) {
        lv_i=0;
        for ( ; lv_i<2; lv_i+=1 ) {
            Wait(30.0, c_timeGame);
            Reward(EventPlayer(),lv_i);
        }
    }
    else {
        Wait(3.0, c_timeGame);
        Reward(EventPlayer(),-2);
    }
    Wait(15.0, c_timeGame);
    Reward(EventPlayer(),9);
    return true;
`;
const source=execFileSync('python',['-c',[
    'import scenario_bind as b, sys',
    'worker,n,counts=b.wait_worker("gt_Demo",sys.stdin.read(),1)',
    'assert n==3',
    'print(b.frame_io({1:("gt_Demo",worker,n,counts)},0))'
].join('\n')],{input:fixture,encoding:'utf8'});
const compile=source=>source.replace(/^(int|fixed|bool|trigger|unit|unitgroup|playergroup|string|timer)\[(\d+)\] (\w+);/gm,
    (_,t,n,k)=>'var '+k+'=Array('+n+').fill(0);')
    .replace(/^(bool|void|int|string) (\w+)\(([^)]*)\) \{/gm,(_,t,n,p)=>
        'function'+(/UMSW_(Sleep|Run)/.test(n)?'*':'')+' '+n+'('+p.replace(/\w+ (\w+)/g,'$1')+') {')
    .replace(/^(\s*)(int|fixed|bool|string|trigger|unit|timer) (\w+);/gm,'$1var $3=0;')
    .replace(/^(\s*)(int|fixed|bool|string|trigger|unit|timer) (\w+)=/gm,'$1var $3=')
    .replaceAll('!UMSW_Sleep(uwSlot,uwDelay)','!(yield* UMSW_Sleep(uwSlot,uwDelay))')
    .replace(/\bWait\(/g,'yield (');
let now=0,who=1;
const bank={},results=[],ready=[];
const api={UMSX_Held:()=>false,UMSX_Bind(){},
 gt_Demo:1,c_timeGame:0,c_timeReal:0,GameGetMissionTime:()=>now,
 TriggerActiveCount:()=>1,TriggerCreate:x=>x,DataTableSetString(){},
 UMS_OnBeforeLoad(){},UMS_OnBeforeSave(){},UMS_OnWorldRestored(){},UMS_OnLoaded(){},
 TriggerExecute(){ready.push(api.UMSW_Run1())},EventPlayer:()=>who,
 IntToString:String,UMS_GetMappedPlayer:p=>p===2?4:p,
 UMS_IsSaving:()=>false,UMS_IsLoading:()=>false,
 Reward:(p,i)=>results.push([p,i]),choose:true
};
for(const t of ['Int','Real','String','Bool']){
 api['UMS_Save'+t]=(k,v)=>bank[k]=v;
 api['UMS_Load'+t]=k=>bank[k]??0;
}
// Galaxy Wait takes a duration and a time domain. JS comma expressions drop the duration.
vm.runInNewContext(compile(source).replaceAll('yield (remaining,c_timeGame)','yield remaining'),api);
api.UMSW_Install();
const pausedWorker=api.UMSW_Run1();
assert.equal(pausedWorker.next().value,30);
now=13;
api.UMSW_Freeze(false,true);
api.UMSX_Held=()=>true;
assert.equal(pausedWorker.next().done,false);
api.UMSX_Held=()=>false;
assert.equal(pausedWorker.next().value,17);
api.uwOwner.fill(0); api.uwEpoch++; now=0;
assert(pausedWorker.next().done);
assert.deepEqual(results.splice(0),[[1,-1]]);
console.log('PASS native wait expiry under the curtain retains 17s of 30s');
const a=api.UMSW_Run1();
assert.equal(a.next().value,30);
now=5;
who=2;
const b=api.UMSW_Run1();
assert.equal(b.next().value,30);
now=17;
api.UMSW_Save(false,true);
assert.equal(bank.UW18Count,2);
assert.equal(bank.UW18_1_left,13);
assert.equal(bank.UW18_2_left,18);
api.choose=false;
who=10;
for(let repeat=0;repeat<20;repeat++){
 now+=100;
 api.UMSW_Load(false,true);
 api.UMSW_Launch(false,true);
 assert.equal(ready.length,2);
 const first=ready.shift(),second=ready.shift();
 assert.equal(first.next().value,13);
 assert.equal(second.next().value,18);
 if(repeat===0){
    assert.equal(a.next().done,true);
    assert.equal(b.next().done,true);
 }
 assert.equal(first.next().value,30);
 assert.equal(second.next().value,30);
 assert.equal(first.next().value,15);
 assert.equal(second.next().value,15);
 assert.equal(first.next().done,true);
 assert.equal(second.next().done,true);
}
assert.deepEqual(results,[[1,-1],[2,-1],...Array(20).fill([[1,0],[4,0],[1,1],[4,1],[1,9],[4,9]]).flat()]);
assert.equal(api.uwOwner.filter(Boolean).length,0);
console.log('PASS 17/30 remaining time, simultaneous invocations, saved branch, loop locals, stale epoch and 20 loads');

// Resume three stack levels and resolve the button by field after a client restart.
const nested=execFileSync('python',['-B','-c',[
    'import scenario_bind as b, sys',
    'code=sys.stdin.read()',
    'body,sites=b.flatten_calls(code.split("// trigger")[1],b.helper_graph(code))',
    'assert sites==[("gf_Outer",1),("gf_Inner",2)]',
    'worker,n,counts=b.wait_worker("gt_Demo",body,1)',
    'assert n==2',
    'print(b.frame_io({1:("gt_Demo",worker,n,counts)},0))'
].join('\n')],{input:[
    'void gf_Inner (int lp_value) {',
    '    int lv_x;',
    '    lv_x = lp_value + 1;',
    '    Wait(10.0, c_timeGame);',
    '    Reward(lv_x,lp_value);',
    '}',
    'void gf_Outer (int lp_value) {',
    '    int lv_x;',
    '    lv_x = lp_value * 2;',
    '    gf_Inner(lv_x);',
    '    Wait(5.0, c_timeGame);',
    '    Reward(lv_x,lp_value);',
    '}',
    '// trigger',
    '    // Actions',
    '    if (!runActions) { return true; }',
    '    Reward(0,0);',
    '    gf_Outer(Arg(4,5));',
    '    Reward(EventDialogControl(),1);',
    '    return true;'
].join('\n'),encoding:'utf8'});
let calls=0;
const ctx={...api,Arg:(a,b)=>{calls++;return a+b},EventDialogControl:()=>300};
ctx.TriggerExecute=()=>ready.push(ctx.UMSW_Run1());
vm.runInNewContext(compile(nested).replaceAll('yield (remaining,c_timeGame)','yield remaining'),ctx);
ctx.UMSW_Install();
const buttonMap=new Map();
Object.assign(ctx,{
 DataTableValueExists:(_,k)=>buttonMap.has(k),
 DataTableSetString:(_,k,v)=>buttonMap.set(k,v),
 DataTableSetInt:(_,k,v)=>buttonMap.set(k,v),
 DataTableGetString:(_,k)=>buttonMap.get(k),
 DataTableGetInt:(_,k)=>buttonMap.get(k),
 DataTableValueRemove:(_,k)=>buttonMap.delete(k)
});
for(let i=1;i<=4096;i++)ctx.UMSW_Track('Slot'+i,10000+i);
ctx.UMSW_Track('Hero',300);
assert.equal(ctx.UMSW_Key(300),'Hero');
for(const i of [1,255,256,257,4096]){
 assert.equal(ctx.UMSW_Key(10000+i),'Slot'+i);
 assert.equal(ctx.UMSW_Button('Slot'+i),10000+i);
}
ctx.UMSW_Track('HeroAlias',300);
assert.equal(ctx.UMSW_Key(300),'Hero');
assert.equal(ctx.UMSW_Button('HeroAlias'),300);
results.length=0;now=0;
const old=ctx.UMSW_Run1();
assert.equal(old.next().value,10);
now=4;ctx.UMSW_Save(false,true);
assert.equal(bank.UW18_1_control1,'Hero');
ctx.UMSW_ResetButtons();
assert.equal(buttonMap.size,0);
assert.equal(ctx.UMSW_Key(300),'?');
assert.equal(ctx.UMSW_Button('Slot257'),-1);
ctx.UMSW_Track('Unrelated',300);
for(let i=1;i<=512;i++)ctx.UMSW_Track('Fresh'+i,20000+i);
ctx.UMSW_Track('Hero',700);
ctx.UMSW_Load(false,true);ctx.UMSW_Launch(false,true);
assert(old.next().done);
const restored=ready.shift();
assert.equal(restored.next().value,6);
assert.equal(restored.next().value,5);
assert(restored.next().done);
assert.equal(calls,1);
assert.deepEqual(results,[[0,0],[19,18],[18,9],[700,1]]);
ctx.UMSW_ResetButtons();ctx.UMSW_Load(false,true);ctx.UMSW_Launch(false,true);
assert.equal(ready.length,0);assert.equal(ctx.uwOverflow,1);
console.log('PASS nested helpers, one argument evaluation, frame isolation, control rebinding and missing-control rejection');

// Resume a blocking scene without launching a second copy of its effects.
const movie=execFileSync('python',['-B','-c',[
    'import scenario_bind as b, sys',
    'worker,n,counts=b.wait_worker("gt_Demo",sys.stdin.read(),1,film=True)',
    'assert n==2',
    'print(b.frame_io({1:("gt_Demo",worker,n,counts)},0))'
].join('\n')],{input:[
    '    // Actions',
    '    if (!runActions) { return true; }',
    '    UMS_FilmCampaign("intro");',
    '    Reward(1,1);',
    '    CutsceneCreateNoPosition("outro",PlayerGroupAll(),true);',
    '    WaitForCutsceneToEnd(CutsceneLastCreated());',
    '    Reward(2,2);',
    '    return true;'
].join('\n'),encoding:'utf8'});
let starts=0;
const film={...api,PlayerGroupAll:()=>0,c_cutsceneNone:0,umsFilmId:44,
 UMS_FilmSlot:id=>id===45?1:16,UMS_FilmHandle:slot=>slot===16?44:slot===1?45:0,
 UMS_FilmLast:()=>film.umsFilmId,CutsceneLastCreated:()=>film.umsFilmId,
 UMS_FilmCampaign:()=>{starts++;return 'playing'},
 UMS_FilmCreateNoPosition:()=>{film.umsFilmId=45;starts++}};
film.TriggerExecute=()=>ready.push(film.UMSW_Run1());
vm.runInNewContext(compile(movie).replaceAll('UMS_FilmCampaign("intro");','yield UMS_FilmCampaign("intro");')
    .replace(/WaitForCutsceneToEnd\(([^;]+)\);/g,'yield $1;'),film);
results.length=0;film.UMSW_Install();
const watch=film.UMSW_Run1();
assert.equal(watch.next().value,'playing');
film.UMSW_Save(false,true);film.UMSW_Load(false,true);film.UMSW_Launch(false,true);
assert(watch.next().done);
const copy=ready.shift();
assert.equal(copy.next().value,44);
assert.equal(copy.next().value,45);
film.UMSW_Save(false,true);film.UMSW_Load(false,true);film.UMSW_Launch(false,true);
assert(copy.next().done);
const last=ready.shift();
assert.equal(last.next().value,45);assert(last.next().done);
assert.equal(starts,2);
assert.deepEqual(results,[[1,1],[2,2]]);
console.log('PASS two film boundaries, no repeated scene start or duplicate post-film actions');

// Suspend inside a value-returning call beyond the old eight-level limit.
const deepInput=Array.from({length:16},(_,i)=>[
    'int gf_L'+i+' (int x) {','    int v;',
    '    v = gf_L'+(i+1)+'(x);','    return v+1;','}'].join('\n')).join('\n')+[
    '', 'int gf_L16 (int x) {','    Wait(9.0, c_timeGame);','    return x;','}',
    '// trigger','    int lv_x;','    // Actions','    if (!runActions) { return true; }',
    '    lv_x = gf_L0(Arg(4,5));','    Reward(lv_x,0);','    return true;'].join('\n');
const deep=execFileSync('python',['-B','-c',[
    'import scenario_bind as b, sys',
    'code=sys.stdin.read()',
    'body,sites=b.flatten_calls(code.split("// trigger")[1],b.helper_graph(code))',
    'worker,n,counts=b.wait_worker("gt_Demo",body,1)',
    'print(b.frame_io({1:("gt_Demo",worker,n,counts)},0))'
].join('\n')],{input:deepInput,encoding:'utf8'});
const depth={...api,Arg:ctx.Arg};
depth.TriggerExecute=()=>ready.push(depth.UMSW_Run1());
vm.runInNewContext(compile(deep).replaceAll('yield (remaining,c_timeGame)','yield remaining'),depth);
depth.UMSW_Install();results.length=0;calls=0;now=0;
const stack=depth.UMSW_Run1();
assert.equal(stack.next().value,9);
now=5;
depth.UMSW_Save(false,true);depth.UMSW_Load(false,true);depth.UMSW_Launch(false,true);
assert(stack.next().done);
const next=ready.shift();
assert.equal(next.next().value,4);
assert(next.next().done);
assert.equal(calls,1);
assert.deepEqual(results,[[25,0]]);
console.log('PASS 17 nested calls restore 4/9 seconds, return the computed value and never replay the initial argument');

// Exercise one source site with a full pool of independently suspended calls.
const capacity = Number(process.env.UMS_TEST_CAPACITY || 512);
assert([512,1024,2048,4096].includes(capacity));
const stressStart=performance.now();
const stressSource=execFileSync('python',['-c',[
    'import scenario_bind as b, sys, ums_scenario.compiler.frames as f',
    'f.CAPACITY='+capacity,
    'worker,n,counts=b.wait_worker("gt_Demo",sys.stdin.read(),1)',
    'print(f.frame_io({1:("gt_Demo",worker,n,counts)},0))'
].join('\n')],{input:fixture,encoding:'utf8'});
let active=capacity,blocked="";
let stopped=0,beforeLoad;
const queue=[],pool={...api,TriggerActiveCount:()=>active,
    UMS_OnBeforeLoad:t=>beforeLoad=t,
    TriggerStop:t=>{assert.equal(t,1);active=0;stopped++},TriggerGetFunction:()=>"gt_Demo",
    DataTableSetString:(_,k,v)=>{if(k==="UMS.Block") blocked=v},
    TriggerExecute:()=>{active++;queue.push(pool.UMSW_Run1())},choose:true,Reward(){}};
vm.runInNewContext(compile(stressSource).replaceAll("yield (remaining,c_timeGame)","yield remaining"),pool);
pool.uwMap.fill(null); // Galaxy initializes unused trigger handles to null.
pool.UMSW_Install();
now=0;
const original=Array.from({length:capacity},()=>pool.UMSW_Run1());
for(const worker of original) assert.equal(worker.next().value,30);
now=13;
assert(pool.UMSW_CheckActive(false,true));
assert(pool.UMSW_Save(false,true));
assert.equal(bank.UW18Count,capacity);
assert.equal(new Set(original.map((_,i)=>bank["UW18_"+(i+1)+"_id"])).size,capacity);
for(const [k,v] of Object.entries({UW18Schema:"bad",UW18Count:capacity+1,UWSeal:1,["UW18_"+capacity+"_id"]:bank["UW18_"+(capacity-1)+"_id"],UW18_1_id:0,["UW18_"+capacity+"_left"]:-1})){
    const old=bank[k];bank[k]=v;
    assert.equal(pool.UMSW_Validate(false,true),false,k);
    bank[k]=old;
}
active++;
assert.equal(pool.UMSW_Park(1,1,1,1),0);
assert.equal(pool.UMSW_CheckActive(false,true),false);
assert.match(blocked,/gt_Demo/);
active--;
now=300;
assert.equal(stopped,0);
assert(pool[beforeLoad](false,true));
assert.equal(active,0);
assert(pool.UMSW_Load(false,true));
assert(pool.UMSW_Launch(false,true));
assert.equal(queue.length,capacity);
for(const worker of original) assert(worker.next().done);
for(const worker of queue) assert.equal(worker.next().value,17);
assert.equal(pool.uwStarted,capacity);
assert(pool.UMSW_CheckActive(false,true));
for(let round=1;round<100;round++){
    const stale=queue.splice(0);
    now+=100;
    assert.equal(active,capacity);
    assert(pool.UMSW_CheckActive(false,true));
    assert(pool[beforeLoad](false,true));
    assert.equal(active,0);
    assert(pool.UMSW_Load(false,true));
    assert(pool.UMSW_Launch(false,true));
    assert.equal(queue.length,capacity);
    for(const worker of stale) assert(worker.next().done);
    for(const worker of queue) assert.equal(worker.next().value,17);
    assert.equal(pool.uwStarted,capacity);
    assert(pool.UMSW_CheckActive(false,true));
}
assert.equal(stopped,100);
const completions=[];
pool.Reward=(p,i)=>completions.push(i);
for(const worker of queue){
    assert.equal(worker.next().value,30);
    assert.equal(worker.next().value,15);
    assert(worker.next().done);
    active--;
}
assert.equal(completions.length,3*capacity);
assert.equal(completions.filter(i=>i===9).length,capacity);
assert(pool.UMSW_CheckActive(false,true));
console.log("PASS",capacity,"live frames x100 rewinds, overflow blocked, corrupt frames rejected",
    Math.round(performance.now()-stressStart),"ms", Math.round(process.memoryUsage().rss/1048576),"MiB process RSS");


// An older live worker in slot 512 must precede the new worker in slot 1.
pool.uwCursor=capacity-2;
active=2;
assert.equal(pool.UMSW_Park(1,1,6,1),capacity-1);
assert.equal(pool.UMSW_Park(1,1,7,1),capacity);
pool.uwOwner[capacity-1]=0;
assert.equal(pool.UMSW_Park(1,1,8,1),1);
assert(pool.UMSW_Save(false,true));
assert.equal(bank.UW18Count,2);
assert.equal(bank.UW18_1_left,7);
assert.equal(bank.UW18_2_left,8);
assert(pool.UMSW_Validate(false,true));
console.log("PASS pre-load worker cancellation, FIFO on pool wrap and duplicate rejection");

// Compile a separate local file through the same callback path as the CLI.
const localSource=execFileSync('python',['-c',[
    'import scenario_bind as b, sys, xml.etree.ElementTree as ET',
    'from pathlib import Path',
    'path=Path("LocalMission.galaxy")',
    'files={path:sys.stdin.read()}',
    'xml=ET.fromstring("<TriggerData><Root/></TriggerData>")',
    '_,runtime,report=b.expand_waits(xml,"",local_files=files)',
    'assert "CustomWait\\t2" in report and "return UMSW_Run1();" in files[path]',
    'assert "Wait(2.0" not in files[path]',
    'print(runtime)'
].join('\n')],{input:`
trigger story;
int DelayCount(int n) { int delta = n + 1; Wait /* held */ (7.0,c_timeGame) ; return delta; }
bool ContinueStory(bool test,bool perform) {
    if (!perform) { return true; }
    int amount;
    int who;
    who=EventPlayer ( );
    amount=DelayCount (StartReward(who)) + 2;
    Wait (2.0,c_timeReal) ;
    Reward(who,amount);
    return true;
}
void RegisterStory() { story=TriggerCreate("ContinueStory"); }
`,encoding:"utf8"});
let real=0,localStarts=0,localActive=0;
const localQueue=[],localRewards=[];
const local={...api,story:null,c_timeReal:1,TimerCreate:()=>1,TimerStart(){},TimerPause(){},
    TimerGetElapsed:()=>real,TriggerActiveCount:t=>t==="story"?localActive:0,
    TriggerStop:t=>{assert.equal(t,"story");localActive=0},
    TriggerExecute:t=>{assert.equal(t,"story");localActive++;localQueue.push(local.UMSW_Run1())},
    StartReward:p=>{assert.equal(p,2);localStarts++;return 17},Reward:(p,n)=>localRewards.push([p,n])};
vm.runInNewContext(compile(localSource).replaceAll(/yield \(remaining,c_time(Game|Real)\)/g,"yield remaining"),local);
local.uwMap.fill(null);
local.UMSW_Install();
local.story="story";
who=2;now=0;localActive=1;
let job=local.UMSW_Run1();
assert.equal(job.next().value,7);
function rewindJob(){
    assert(local.UMSW_CheckActive(false,true));
    assert(local.UMSW_Save(false,true));
    assert(local.UMSW_Validate(false,true));
    local.UMSW_StopWorkers(false,true);
    now+=100;real+=50;who=9;
    assert(local.UMSW_Load(false,true));
    assert(local.UMSW_Launch(false,true));
    assert(job.next().done);
    job=localQueue.shift();
}
now=4;rewindJob();
assert.equal(job.next().value,3);
now+=3;
assert.equal(job.next().value,2);
real+=0.75;
rewindJob();
assert.equal(job.next().value,1.25);
assert(job.next().done);
assert.equal(localStarts,1);
assert.deepEqual(localRewards,[[4,20]]);
console.log("PASS local callback registered late, mixed game and real deadlines, remapped player and once-only reward");

// Compare the whole reward timeline against an uninterrupted run. Galaxy owns
// the worker, frame serialization and sample hash. The harness models the world.
function playMission(cut) {
    Object.assign(world,{life:40,minerals:50,upgrade:1});
    now=0;
    who=3;
    const trace=[];
    let active=1,resumed;
    const client={...api,choose:true,TriggerActiveCount:()=>active,
        TriggerStop(){active=0},
        TriggerExecute(){active++;resumed=client.UMSW_Run1()},
        Reward(p,step){
            assert.equal(p,3);
            if(step===-1) world.minerals+=10;
            if(step===0) world.life-=5;
            if(step===1) world.upgrade++;
            if(step===9) world.minerals+=100;
            trace.push([now,step,compare()[1],{...world}]);
        }};
    vm.runInNewContext(compile(source).replaceAll("yield (remaining,c_timeGame)","yield remaining"),client);
    client.uwMap.fill(null);
    client.UMSW_Install();
    let worker=client.UMSW_Run1();
    for(let delay=worker.next();!delay.done;delay=worker.next()){
        const end=now+delay.value;
        if(now<=cut && cut<end){
            now=cut;
            const checkpoint={...world};
            assert(client.UMSW_CheckActive(false,true));
            assert(client.UMSW_Save(false,true));
            // Advance into the following action before returning to the cut.
            now=end;
            const keep=trace.length;
            const advanced=worker.next();
            if(advanced.done) active--;
            assert.notDeepEqual(world,checkpoint);
            trace.length=keep;
            assert(client.UMSW_Validate(false,true));
            client.UMSW_StopWorkers(false,true);
            Object.assign(world,checkpoint);
            now=cut;
            assert(client.UMSW_Load(false,true));
            assert(client.UMSW_Launch(false,true));
            assert(worker.next().done);
            worker=resumed;
            assert.equal(worker.next().value,end-cut);
        }
        now=end;
    }
    return trace;
}
const baseline=playMission(-1);
assert.deepEqual(baseline.map(r=>r[0]),[0,30,60,75]);
assert.equal(new Set(baseline.map(r=>r[2])).size,4);
// Include each boundary and the last 1/16 second before the next action.
const ticks = 75 * 16;
for(let tick=0;tick<ticks;tick++){
    const cut = tick / 16;
    assert.deepEqual(playMission(cut),baseline,"reward timeline at "+cut);
}
console.log("PASS uninterrupted vs restored mission at all 1200 cuts, action times and world sample hashes");

// A checkpoint may only commit if every parked reference can round-trip.
const refsSource=execFileSync("python",["-c",[
    "from ums_scenario.compiler.frames import frame_io",
    "print(frame_io({1:('gt_Demo','',1,dict(unit=1,unitgroup=1,playergroup=1))},0))"
].join("\n")],{encoding:"utf8"});
const alive={id:1},dead={id:2},units=new Map([[1,alive]]);
const data=new Map();
let rejection="";
const refs={...api,c_maxPlayers:6,c_unitCountAll:0,
    DataTableSetString:(_,key,value)=>{if(key==="UMS.Block") rejection=value},
    PlayerGroupEmpty:()=>new Set(),PlayerGroupHasPlayer:(g,p)=>g.has(p),
    PlayerGroupAdd:(g,p)=>g.add(p),UnitGroupCount:g=>g.length,
    UMS_SaveUnit:(key,u)=>data.set(key,u?.id),UMS_LoadUnit:key=>units.get(data.get(key))??null,
    UMS_SaveGroup:(key,g)=>data.set(key,g.map(u=>u.id)),
    UMS_LoadGroup:key=>data.get(key).map(id=>units.get(id)).filter(Boolean)};
for(const kind of ["Int","Bool"]){
    refs["UMS_Save"+kind]=(k,v)=>data.set(kind+k,v);
    refs["UMS_Load"+kind]=k=>data.get(kind+k);
}
vm.runInNewContext(compile(refsSource),refs);
refs.uwOwner[1]=1;
refs.uwDataunit1[1]=dead;
refs.uwDataunitgroup1[1]=null;
refs.uwDataplayergroup1[1]=null;
refs.UMSW_Fields(1,"a",true);
assert.match(rejection,/Missing wait unit/);
refs.uwDataunit1[1]=alive;
refs.uwDataunitgroup1[1]=[alive,dead];
refs.UMSW_Fields(1,"a",true);
assert.match(rejection,/Missing wait group member/);
rejection="";
refs.uwDataunitgroup1[1]=[alive];
refs.UMSW_Fields(1,"a",true);
assert.equal(rejection,"");
refs.uwDataplayergroup1[1]=new Set([2]);
refs.UMSW_Fields(1,"b",true);
const replacement={id:1};
units.set(1,replacement);
refs.UMSW_Fields(1,"a",false);
assert.equal(refs.uwDataunit1[1],replacement);
assert.deepEqual(refs.uwDataunitgroup1[1],[replacement]);
assert.equal(refs.uwDataplayergroup1[1],null);
refs.UMSW_Fields(1,"b",false);
assert.deepEqual([...refs.uwDataplayergroup1[1]],[4]);
assert.equal(refs.uwOwner[1],1);
data.set("bunitgroup1",[2]);
refs.UMSW_Fields(1,"b",false);
assert.equal(refs.uwOwner[1],0);
console.log("PASS missing wait references block capture, groups remap, null stays distinct and incomplete restore fails");

// The trigger factory may return a different callback on every call.
const dynamic=execFileSync('python',['-c',[
    'import scenario_bind as b, sys, xml.etree.ElementTree as ET',
    'from pathlib import Path',
    'p=Path("Dynamic.galaxy")',
    'files={p:sys.stdin.read()}',
    'xml=ET.fromstring("<TriggerData><Root/></TriggerData>")',
    'code,runtime,report=b.expand_waits(xml,"",local_files=files)',
    'assert "Blocked" in report and "UMSW_WatchCreate(Choose())" in files[p]',
    'assert "UMSW_WatchDestroy(t)" in files[p] and "/* TriggerCreate(x) */" in files[p]',
    'print(code+runtime)'
].join('\n')],{input:'void Install(){ /* TriggerCreate(x) */ trigger t=TriggerCreate(Choose()); TriggerDestroy(t); }',encoding:"utf8"});
let seq=0,running=null;
const tracked={...api,TriggerCreate:name=>({name,id:++seq}),TriggerDestroy(){},
    TriggerGetFunction:t=>t.name,TriggerActiveCount:t=>t===running?1:0};
vm.runInNewContext(compile(dynamic.replace('trigger UMSW_WatchCreate','int UMSW_WatchCreate')),tracked);
tracked.uwMap.fill(null);
const firstDynamic=tracked.UMSW_WatchCreate("first");
running=tracked.UMSW_WatchCreate("second");
assert.equal(tracked.UMSW_CheckActive(false,true),false);
tracked.UMSW_WatchDestroy(firstDynamic);
assert.equal(tracked.UMSW_CheckActive(false,true),false);
tracked.UMSW_WatchDestroy(running);
assert.equal(tracked.UMSW_CheckActive(false,true),true);
for(let i=0;i<512;i++)tracked.UMSW_WatchCreate("idle");
assert.equal(tracked.UMSW_CheckActive(false,true),true);
tracked.UMSW_WatchCreate("excess");
assert.equal(tracked.UMSW_CheckActive(false,true),false);
console.log("PASS dynamic callbacks block while active, release on destroy, fail closed on overflow");

// A helper executing in the caller's thread uses a private handle only on resume.
let activeHost=1,reason="";
const hosts={...api,TriggerActiveCount:t=>t===1?activeHost:0,TriggerGetFunction:t=>"Host"+t,
 UMSX_StoppedTrigger:()=>1,DataTableSetString:(_,k,v)=>{if(k==="UMS.Block")reason=v}};
vm.runInNewContext(compile(source),hosts);
hosts.uwMap.fill(null);
hosts.UMSW_Install();
hosts.uwMap[2]=2;
hosts.uwLimit[2]=1;
const helperSlot=hosts.UMSW_Park(2,1,3,1);
assert(hosts.UMSW_CheckActive(false,true));
assert.equal(hosts.uwParked[1],1);
assert.equal(hosts.uwParked[2],0);
assert.equal(hosts.uwOwner[helperSlot],2);
activeHost=2;
assert.equal(hosts.UMSW_CheckActive(false,true),false);
assert.match(reason,/handler #1 active 2 .*frames 1/);
hosts.UMSW_CancelStopped(false,true);
assert.equal(hosts.uwOwner[helperSlot],0);
activeHost=1;
hosts.UMSW_Park(1,1,10,1);
assert(hosts.UMSW_CheckActive(false,true));
console.log("PASS helper counted on real host, stale frame released on stop, untracked invocation rejected");
