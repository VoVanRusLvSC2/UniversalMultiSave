// TriggerExecute ignores callback return values. Exercise the exact phase
// bridge with an engine that only observes data-table error channels.
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const code = process.argv[2] ? readFileSync(process.argv[2],'utf8') :
    readFileSync(new URL('../ums_scenario/galaxy/OrderedPhases54.galaxy',import.meta.url),'utf8')
    .replace('@prepare', ['UMSF50_OrderedA','UMSF54_PlayerRowsB'].map(f =>
        'if (!'+f+'(2)) { return UMSF54_OrderIssue(2,"'+f+'"); }').join('\n    '));
const names = [...code.matchAll(/if \(!((?:UMSF50_Ordered|UMSF54_PlayerRows)\w+)\(2\)\)/g)].map(m=>m[1]);
assert.ok(names.length);
const methods = ['UMSF54_OrderIssue','UMSF54_PrepareLayers'].map(name => {
    const body = code.match(new RegExp('^bool '+name+'\\([^]*?^\\}', 'gm'));
    assert.equal(body?.length, 1, name);
    return body[0].replace(/^bool (\w+)\(([^)]*)\)/, (_,f,args)=>
        'function '+f+'('+args.replace(/\b(?:int|bool|string) /g,'')+')')
        .replace(/^(\s*)string /gm,'$1let ');
});
const table = {}, called = [];
const api = vm.createContext({
    IntToString:String,
    DataTableSetString:(_,k,v)=>{table[k]=v;},
    DataTableGetString:(_,k)=>table[k]??'',
});
vm.runInContext(methods.join('\n'),api);
for(let pass=0;pass<4;pass++) {
    const channel = pass<2?'UMS.Block':'UMS.VerifyError';
    delete table[channel];
    assert.equal(api.UMSF54_OrderIssue(pass,names[0]),false);
    assert.ok(table[channel].includes(names[0]));
    assert.ok(table[channel].endsWith('phase '+pass));
    table[channel]='original diagnostic';
    api.UMSF54_OrderIssue(pass,names[0]);
    assert.equal(table[channel],'original diagnostic');
}
for (const required of names) {
    for (const fail of [true,false]) {
        table['UMS.VerifyError']='';
        called.length=0;
        for (const id of names) {
            api[id]=pass=>{
                assert.equal(pass,2);
                called.push(id);
                return !(fail && id===required);
            };
        }
        api.UMSF54_PrepareLayers(true,false);
        assert.equal(called.length,0);
        api.UMSF54_PrepareLayers(true,true);
        const reason=table['UMS.VerifyError'];
        assert.deepEqual(called,fail?names.slice(0,names.indexOf(required)+1):names);
        if(fail) assert.ok(reason.includes(required));
        else assert.equal(reason,'');
    }
}
console.log('PASS ordered preflight and rebuild errors, sibling cancellation, recovery retry for',names.length,'families');
