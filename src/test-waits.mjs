// Execute the actual generated workers. Generator yields simulate suspended Galaxy threads.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import vm from 'node:vm';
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
const compile=source=>source.replace(/^(int|fixed|bool|trigger|unit|string)\[(\d+)\] (\w+);/gm,
    (_,t,n,k)=>'var '+k+'=Array('+n+').fill(0);')
    .replace(/^(bool|void|int|string) (\w+)\(([^)]*)\) \{/gm,(_,t,n,p)=>
        'function'+(/UMSW_(Sleep|Run)/.test(n)?'*':'')+' '+n+'('+p.replace(/\w+ (\w+)/g,'$1')+') {')
    .replace(/^(\s*)(int|fixed|bool|string|trigger|unit) (\w+);/gm,'$1var $3=0;')
    .replace(/^(\s*)(int|fixed|bool|string|trigger|unit) (\w+)=/gm,'$1var $3=')
    .replaceAll('!UMSW_Sleep(uwSlot,uwDelay)','!(yield* UMSW_Sleep(uwSlot,uwDelay))')
    .replace(/\bWait\(/g,'yield (');
let now=0,who=1;
const bank={},results=[],ready=[];
const api={UMSX_Held:()=>false,UMSX_Bind(){},
 gt_Demo:1,c_timeGame:0,c_timeReal:0,GameGetMissionTime:()=>now,
 TriggerActiveCount:()=>1,TriggerCreate:x=>x,DataTableSetString(){},
 UMS_OnBeforeSave(){},UMS_OnWorldRestored(){},UMS_OnLoaded(){},
 TriggerExecute(){ready.push(api.UMSW_Run1())},EventPlayer:()=>who,
 IntToString:String,UMS_GetMappedPlayer:p=>p===2?4:p,
 UMS_IsSaving:()=>false,UMS_IsLoading:()=>false,
 Reward:(p,i)=>results.push([p,i]),choose:true
};
for(const t of ['Int','Real','String']){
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
ctx.UMSW_Install();ctx.UMSW_Track('Hero',300);
results.length=0;now=0;
const old=ctx.UMSW_Run1();
assert.equal(old.next().value,10);
now=4;ctx.UMSW_Save(false,true);
assert.equal(bank.UW18_1_control1,'Hero');
ctx.uwButtonCount=0;ctx.UMSW_Track('Unrelated',300);ctx.UMSW_Track('Hero',700);
ctx.UMSW_Load(false,true);ctx.UMSW_Launch(false,true);
assert(old.next().done);
const restored=ready.shift();
assert.equal(restored.next().value,6);
assert.equal(restored.next().value,5);
assert(restored.next().done);
assert.equal(calls,1);
assert.deepEqual(results,[[0,0],[19,18],[18,9],[700,1]]);
ctx.uwButtonCount=0;ctx.UMSW_Load(false,true);ctx.UMSW_Launch(false,true);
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
