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
const code=source.replace(/^(int|fixed|bool|trigger|unit)\[(\d+)\] (\w+);/gm,
    (_,t,n,k)=>'var '+k+'=Array('+n+').fill(0);')
    .replace(/^(bool|void|int) (\w+)\(([^)]*)\) \{/gm,(_,t,n,p)=>
        'function'+(/UMSW_(Sleep|Run)/.test(n)?'*':'')+' '+n+'('+p.replace(/\w+ (\w+)/g,'$1')+') {')
    .replace(/^(\s*)(int|fixed|bool|string|trigger|unit) (\w+);/gm,'$1var $3=0;')
    .replace(/^(\s*)(int|fixed|bool|string|trigger|unit) (\w+)=/gm,'$1var $3=')
    .replaceAll('!UMSW_Sleep(uwSlot,uwDelay)','!(yield* UMSW_Sleep(uwSlot,uwDelay))')
    .replace(/\bWait\(/g,'yield (');
let now=0,who=1;
const bank={},results=[],ready=[];
const api={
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
vm.runInNewContext(code.replaceAll('yield (delay,c_timeGame)','yield delay'),api);
api.UMSW_Install();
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
for(let repeat=0;repeat<5;repeat++){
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
assert.deepEqual(results,[[1,-1],[2,-1],...Array(5).fill([[1,0],[4,0],[1,1],[4,1],[1,9],[4,9]]).flat()]);
assert.equal(api.uwOwner.filter(Boolean).length,0);
console.log('PASS 17/30 remaining time, simultaneous invocations, saved branch, loop locals, stale epoch and five loads');
