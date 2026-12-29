// Exercise the generated listener lifecycle and public AI flags with simulated natives.
import {execFileSync} from 'node:child_process';
import assert from 'node:assert/strict';
import vm from 'node:vm';
const source=execFileSync('python',['-B','-c',[
    'import scenario_bind as b',
    'from ums_scenario.templates import galaxy',
    'from xml.etree import ElementTree as E',
    'ev="TriggerAddEventTimer(gt_Expired, gv_wave);"',
    'ui="TriggerAddEventDialogControl(gt_Click, c_playerAny, gv_ui.lv_ok, c_triggerControlEventTypeClick);"',
    'code="trigger gt_Expired;\\ntrigger gt_Click;\\nbool gt_Expired_Func(bool testConds,bool runActions) {}\\nbool gt_Click_Func(bool testConds,bool runActions) {}\\nvoid InitEvents(){\\n"+ev+"\\n"+ui+"\\n}"',
    'tree=E.fromstring("<T><Element Type=\\"FunctionCall\\"><ScriptCode>"+ev+"\\n"+ui+"</ScriptCode></Element></T>")',
    'changed,bindings,report=b.bind_events(tree,code)',
    'assert report.count("BoundEvent")==2 and changed.count("Bind(true)")==2',
    'assert tree.find("Element/ScriptCode").text.count("Bind(true)")==2',
    'assert "AIGetDifficulty" in b.generate("AICampaignStart(1);",[],[])[0]',
    'assert "AIGetDifficulty" not in b.generate("",[],[])[0]',
    'print(bindings+galaxy("AIOptions"))'
].join('\n')],{encoding:'utf8'});
const code=source.replace(/^bool gt_.*;$/gm,'')
    .replace(/^(bool|void) (\w+)\(([^)]*)\) \{/gm,(_,t,n,p)=>
        'function '+n+'('+p.replace(/\w+ (\w+)/g,'$1')+') {')
    .replace(/^(\s*)(int|bool|string|trigger) (\w+);/gm,'$1var $3=null;')
    .replace(/^(\s*)(int|bool|string) (\w+)=/gm,'$1var $3=');
const registry=new Map(),bank=new Map(),flags=Array.from({length:36},(_,k)=>k%3===0);
let count=0,enabled=true,loading=false;
const api={
 gt_Expired:4,gt_Click:7,gv_wave:10,gv_ui:{lv_ok:15},c_playerAny:-1,c_triggerControlEventTypeClick:1,
 TriggerCreate:name=>({name}),TriggerDestroy:t=>registry.delete(t),
 TriggerAddEventTimer:(t,id)=>registry.set(t,id),TriggerAddEventDialogControl:(t,p,id)=>registry.set(t,id),
 TriggerIsEnabled:()=>enabled,UMS_IsLoading:()=>loading,gt_Expired_Func:()=>{count++;return true},
 UMS_SaveBool:(k,v)=>bank.set(k,v),UMS_LoadBool:k=>bank.get(k),
 UMS_SaveInt:(k,v)=>bank.set(k,v),UMS_LoadInt:k=>bank.get(k)??0,
 IntToString:String,c_maxPlayers:16,c_playerTypeComputer:3,c_playerStatusActive:1,
 PlayerType:p=>p===8?3:1,PlayerStatus:()=>1,AIIsCampaign:p=>p===8,
 AIGetDifficulty:(p,k)=>{assert.equal(p,8);return flags[k]},
 AISetDifficulty:(p,k,value)=>{assert.equal(p,8);flags[k]=value}
};
vm.runInNewContext(code,api);
api.UMSE_1Bind(true);api.UMSE_2Bind(true);api.UMSE_IO(true);
api.gv_wave=11;api.gv_ui.lv_ok=16;
for(let i=0;i<20;i++)api.UMSE_IO(false);
assert.deepEqual([...registry.values()],[11,16]);
enabled=false;assert(!api.UMSE_1Event(false,true));
enabled=true;loading=true;assert(!api.UMSE_1Event(false,true));
loading=false;assert(api.UMSE_1Event(false,true));assert.equal(count,1);
api.UMSE_1Bind(false);api.UMSE_IO(true);api.UMSE_1Bind(true);api.UMSE_IO(false);
assert.deepEqual([...registry.values()],[16]);
const before=flags.slice();
api.UMSA_Options(true);flags.fill(false);api.UMSA_Options(false);assert.deepEqual(flags,before);
console.log('PASS 20 listener reloads, changed timer and button, disabled endpoint, removal and 36 campaign AI flags');
