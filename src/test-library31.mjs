// Execute the actual generated workers. Generator yields simulate suspended Galaxy threads.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import vm from 'node:vm';

// Exercise both sides of a synchronous join, from the actual generated workers.
const source=execFileSync("python",["-c",`
from ums_scenario.waits import wait_worker,frame_io,helper_graph,flatten_calls
start="// Actions\\nif (!runActions) { return true; }\\n"
helpers=helper_graph('int Depth(int v) { while (v>0) { if(v==2){Wait(7.0,c_timeGame);return v;} v-=1; } return 0; }')
body,_=flatten_calls(start+'Reward(1); Reward(Depth(3)); return true;',helpers)
one=wait_worker('gt_Parent',start+'Reward(0); TriggerExecute(gt_Child,true,true); Reward(3); return true;',1)
two=wait_worker('gt_Child',body,2)
print(frame_io({1:('gt_Parent',*one),2:('gt_Child',*two)},0))
`],{encoding:'utf8'});
const compile=source=>source.replace(/^(int|fixed|bool|trigger|unit|unitgroup|playergroup|string|timer)\[(\d+)\] (\w+);/gm,
    (_,t,n,k)=>'var '+k+'=Array('+n+').fill(0);')
    .replace(/^(bool|void|int|string) (\w+)\(([^)]*)\) \{/gm,(_,t,n,p)=>
        'function'+(/UMSW_(Sleep|Run|Rejoin|Call|EndBlock)/.test(n)?'*':'')+' '+n+'('+p.replace(/\w+ (\w+)/g,'$1')+') {')
    .replace(/^(\s*)(int|fixed|bool|string|trigger|unit|timer) (\w+);/gm,'$1var $3=0;')
    .replace(/^(\s*)(int|fixed|bool|string|trigger|unit|timer) (\w+)=/gm,'$1var $3=')
    .replaceAll('!UMSW_Sleep(uwSlot,uwDelay)','!(yield* UMSW_Sleep(uwSlot,uwDelay))')
    .replace(/!UMSW_(Call|Rejoin)\(([^;]+?)\)\) \{/g,'!(yield* UMSW_$1($2))) {')
    .replaceAll("return UMSW_EndBlock(i,epoch);","return yield* UMSW_EndBlock(i,epoch);")
    .replaceAll("TriggerExecute(target,testConds,blocking);","yield* TriggerExecute(target,testConds,blocking);")
    .replace(/\bWait\(/g,'yield (');

const bank={},results=[],active=new Set([1,2]);
const api={
 gt_Parent:1,gt_Child:2,UMS_IsLoading:()=>false,UMS_IsSaving:()=>false,UMSX_Held:()=>false,
 UMSX_Bind(){},UMS_OnBeforeLoad(){},TriggerCreate:s=>s,GameGetMissionTime:()=>0,
 IntToString:String,TriggerGetFunction:String,DataTableSetString(){},TriggerActiveCount:t=>active.has(t)?1:0,
 c_timeGame:0,c_timeReal:1,Reward:x=>results.push(x),
 *TriggerExecute(child,check,sync){assert.equal(child,2);assert(sync&&check);yield* api.UMSW_Run2();}
};
for(const t of ['Int','Real','String','Bool']){
 api['UMS_Save'+t]=(k,v)=>bank[k]=v;
 api['UMS_Load'+t]=k=>bank[k]??0;
}
vm.runInNewContext(compile(source).replaceAll('yield (remaining,c_timeGame)','yield remaining'),api);
api.UMSW_Install();
const original=api.UMSW_Run1();
assert.equal(original.next().value,7);
assert.deepEqual(results,[0,1]);
assert(api.UMSW_CheckActive(false,true));
const count=api.TriggerActiveCount;
api.TriggerActiveCount=t=>t===2?2:1;
assert.equal(api.UMSW_CheckActive(false,true),false);
api.TriggerActiveCount=count;
assert(api.UMSW_Save(false,true));
assert.equal(bank.UW18_1_child,2);
assert(api.UMSW_Validate(false,true));
bank.UW18_1_child=1;
assert.equal(api.UMSW_Validate(false,true),false);
bank.UW18_1_child=2;
assert(api.UMSW_Load(false,true));
assert(original.next().done);
const parent=api.UMSW_Run1(),child=api.UMSW_Run2();
assert(!parent.next().done);
assert.equal(child.next().value,7);
assert(child.next().done);
active.delete(2);
assert(parent.next().done);
assert.deepEqual(results,[0,1,2,3]);
console.log("PASS joined callback, nested early return, stale parent, ambiguous child and invalid owner");

// Two identical caller/callee pairs resume independently, even in reverse order.
const simultaneous={...api,TriggerActiveCount:t=>t===1||t===2?2:0,
 *TriggerExecute(){yield* simultaneous.UMSW_Run2();}};
vm.runInNewContext(compile(source).replaceAll('yield (remaining,c_timeGame)','yield remaining'),simultaneous);
simultaneous.uwMap.fill(null);
simultaneous.UMSW_Install();
results.length=0;
const left=simultaneous.UMSW_Run1(),right=simultaneous.UMSW_Run1();
assert.equal(left.next().value,7);assert.equal(right.next().value,7);
assert(simultaneous.UMSW_CheckActive(false,true));
assert(simultaneous.UMSW_Save(false,true));
assert.deepEqual([bank.UW18_1_link,bank.UW18_3_link],[2,4]);
assert(simultaneous.UMSW_Validate(false,true));
bank.UW18_1_link=4;
assert(!simultaneous.UMSW_Validate(false,true));
bank.UW18_1_link=2;
assert(simultaneous.UMSW_Load(false,true));
assert(left.next().done && right.next().done);
const pa=simultaneous.UMSW_Run1(),pb=simultaneous.UMSW_Run1();
const ca=simultaneous.UMSW_Run2(),cb=simultaneous.UMSW_Run2();
assert(!pa.next().done && !pb.next().done);
assert.equal(ca.next().value,7);assert.equal(cb.next().value,7);
assert(cb.next().done && pb.next().done);
assert(!pa.next().done);
assert(ca.next().done && pa.next().done);
assert.deepEqual(results,[0,1,0,1,2,3,2,3]);
console.log("PASS concurrent blocking calls, reverse child completion and corrupt shared link refused");
