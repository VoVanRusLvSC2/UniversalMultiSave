import vm from 'node:vm';
import fs from 'node:fs';
const bank=fs.readFileSync('mod/Bank.galaxy','utf8');
const start=bank.indexOf('bool ums_valid(');
const check=bank.slice(start,bank.indexOf('\n}',start)+2)
 .replace(/^bool ums_valid\(bool verifyChecksum\)/,'function ums_valid(verifyChecksum)')
 .replace(/^    (int|string) /gm,'    let ');
export function bankFixture(){
const record={format:'12',IXTCount:'0',version:'1',users:'1',map:'Intro',count:'0',emptyWorld:'1',Check:'42'};
const env={ums_bound:0,ums_src:record,ums_sec:'work',ums_map:'Intro',ums_version:1,c_maxPlayers:16,
 ums_num:String,ums_saving:true,ums_error:'',ums_get:k=>record[k]??'',ums_int:k=>Number(record[k])|0,
 UMSX_TotalKeyCount:()=>Object.keys(record).length,UMSX_BankKeyExists:(b,s,k)=>k in b,ums_sum:()=>42};
env.ums_i=(s,i)=>Number(s.split(" ")[i-1])|0;
vm.runInNewContext(check,env);
return {record,env};
}

export function validateRows(rows){
 const {record,env}=bankFixture();
 for(const [key,value] of rows) record[key]=String(value);
 for(const saving of [true,false]){
  env.ums_saving=saving;
  if(!env.ums_valid(true)) throw new Error(env.ums_error || 'Technology or catalog row failed validation');
 }
}
