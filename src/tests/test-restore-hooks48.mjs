// Run the actual post-spawn portion of ums_rebuild with deterministic hook callbacks.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const source = fs.readFileSync('mod/Interface.galaxy','utf8');
const core = fs.readFileSync('mod/Core.galaxy','utf8');
const callback = (src, name) => {
    const body = src.match(new RegExp('^(?:void|bool) '+name+'\\([^)]*\\) \\{[^]*?^}', 'm'))?.[0];
    return body?.replace(/^(?:void|bool) (\w+)\((?:int )?(\w*)\)/,'function $1($2)')
                .replace(/^(\s*)int /gm,'$1let ') ?? '';
};
const start = source.indexOf('ums_step(68,', source.indexOf('bool ums_rebuild()'));
const end = source.indexOf('\n}',start);
assert(start > 0 && end > start);
const script = [callback(core,'ums_fire'),callback(source,'ums_restoreHooks'),
    'function run(){'+source.slice(start,end)+'}'].join('\n');

for(const rescue of [false,true]){
    const phases = rescue ? [17,18,19] : [17,18,9,10,11,12,13,14,19,4];
    const expected = phases.flatMap(p=>[p+'a',p+'b']);
    for(const fail of ['', 'fields', 'objects', ...expected]){
        const calls=[];
        const table={'UMS.VerifyError':fail==='objects'?'objects':''};
        const env={
            count:5, ums_integrity:false, ums_reverting:rescue, ums_triggerIssue:'',
            ums_hooks:Array.from({length:21},(_,p)=>[p+'a',p+'off',p+'b']),
            ums_hookCount:Array(21).fill(3), TriggerIsEnabled:event=>!event.endsWith('off'),
            TriggerExecute(event,conditions,wait){
                assert(conditions && wait);
                calls.push(event);
                if(event===fail)table['UMS.VerifyError']=event;
            },
            DataTableSetString:(_,key,value)=>table[key]=value,DataTableGetString:(_,key)=>table[key],
            ums_fieldsIO(){if(fail==='fields')table['UMS.VerifyError']='fields'},
            ums_measure:()=>true
        };
        for(const name of ['step','rebuildDialogs','extra','int','real','get','table','logIO',
                           'triggerIO','sequenceIO','directIO','view','resumeFog','fogIO']){
            env['ums_'+name]=()=>0;
        }
        env.UMS_SetMissionTime=()=>{};
        const ok=vm.runInNewContext(script+'\nrun()',env);
        const limit=fail==='objects'?0:fail==='fields'?4:fail?expected.indexOf(fail)+1:expected.length;
        assert.deepEqual(calls,expected.slice(0,limit),'callbacks after failure at '+fail);
        assert.equal(ok,!fail);
        assert.equal(env.ums_integrity,!fail);
        if(fail)assert.equal(env.ums_error,fail);
    }
}
console.log("PASS restore hooks stop on first invalid field, sibling or final callback in normal and recovery passes");
