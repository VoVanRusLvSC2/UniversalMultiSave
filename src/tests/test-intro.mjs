// Run the real validator with a minimal cinematic-only checkpoint.
import assert from 'node:assert/strict';
import vm from 'node:vm';
import fs from 'node:fs';
const bank=fs.readFileSync('mod/Bank.galaxy','utf8');
const start=bank.indexOf('bool ums_valid(');
const check=bank.slice(start,bank.indexOf('\n}',start)+2)
 .replace(/^bool ums_valid\(bool verifyChecksum\)/,'function ums_valid(verifyChecksum)')
 .replace(/^    (int|string) /gm,'    let ');
const record={format:'12',IXTCount:'0',version:'1',users:'1',map:'Intro',count:'0',emptyWorld:'1',Check:'42'};
const env={ums_src:record,ums_sec:'work',ums_map:'Intro',ums_version:1,c_maxPlayers:16,
 ums_num:String,ums_saving:true,ums_error:'',ums_get:k=>record[k]??'',ums_int:k=>Number(record[k])|0,
 UMSX_TotalKeyCount:()=>Object.keys(record).length,UMSX_BankKeyExists:(b,s,k)=>k in b,ums_sum:()=>42};
vm.runInNewContext(check,env);
assert.equal(env.ums_valid(true),true);
for (const count of ['', 'NaN', '-1', '1', '2147483647']) {
 record.IXTCount=count;
 assert.equal(env.ums_valid(true),false);
}
Object.assign(record,{IXTCount:'1',IXT0:'9',SXT0:'Stim'});
assert.equal(env.ums_valid(true),false);
record.IXT0C='0';
assert.equal(env.ums_valid(true),true);
for (const invalid of ['0','128','-1','9foo']) {
 record.IXT0=invalid;
 assert.equal(env.ums_valid(true),false);
}
record.IXT0='14';
record.SXT0='';
assert.equal(env.ums_valid(true),false);
record.SXT0='Marine';
assert.equal(env.ums_valid(true),true);
delete record.emptyWorld;
assert.equal(env.ums_valid(true),false);
assert.match(env.ums_error,/object count/);
record.emptyWorld='1';
record.count='broken';
assert.equal(env.ums_valid(false),false);
delete record.count;
assert.equal(env.ums_valid(false),false);
record.count='0';
record.Check='43';
assert.equal(env.ums_valid(true),false);
console.log('PASS cinematic-only checkpoint, malformed and absent count, checksum mismatch');
