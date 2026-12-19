// Run the actual UMS helper bodies with simulated engine time and per-player HUD.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const src=['Core','Interface'].map(n=>fs.readFileSync(n+'.galaxy','utf8')).join('\n');
let code='';
for (let name of ['ums_number','ums_real','ums_int','UMS_GetMissionTime','UMS_SetMissionTime','UMS_ResetMissionTime','UMS_SetLoadingOverlay','ums_maskHud']) {
 const a=src.indexOf(' '+name+'(');
 const start=src.lastIndexOf('\n',a)+1;
 let end=src.indexOf('{',a)+1, depth=1;
 while(depth){ if(src[end]=='{')++depth; if(src[end]=='}')--depth; ++end; }
 code+=src.slice(start,end)+'\n';
}
code=code.replace(/^(int|fixed|void) (\w+)\(([^)]*)\) \{/gm,(_,t,n,args)=>'function '+n+'('+args.replace(/\w+ (\w+)/g,'$1')+') {')
         .replace(/^    (int|playergroup) /gm,'    let ');
const array=()=>Array.from({length:16},()=>Array(64).fill(false));
let time=9.75;
const hud=array(),dialogs=array();hud[1][0]=true;hud[15][3]=true;dialogs[1][9]=true;
const api={c_syncFrameTypeTextTag:37,c_maxPlayers:16,ums_human:p=>p==1||p==15,ums_get:k=>k=='user1'?'1':'',
 StringToInt:s=>{assert.notEqual(s,'');return Number(s)},StringToFixed:s=>{assert.notEqual(s,'');return Number(s)},
 UMS_IsOpen:()=>true,GameGetMissionTime:()=>time,ums_frozen:false,ums_masked:false,
 ums_hud:array(),ums_overlayVisible:array(),ums_overlays:[],ums_overlayCount:0,
 PlayerGroupSingle:p=>p,DialogIsVisible:(i,p)=>dialogs[p][i],DialogSetVisible:(i,p,v)=>dialogs[p][i]=v,
 UIFrameVisible:(p,i)=>hud[p][i],UISetFrameVisible:(p,i,v)=>hud[p][i]=v};
for(const [i,n] of Object.entries({0:'MenuBar',2:'TipAlertPanel',3:'ObjectivePanel',6:'ResourcePanel',14:'AlertPanel',15:'HeroPanel',28:'MissionTimePanel',31:'ConsolePanel'}))api['c_syncFrameType'+n]=Number(i);
vm.runInNewContext(code,api);
for(let p=1;p<16;p++)assert.equal(api.ums_int('user'+p),p==1?1:0);
assert.equal(api.ums_real(''),0);
api.UMS_ResetMissionTime();time+=0.375;assert.equal(api.UMS_GetMissionTime(),0.375);
api.UMS_SetMissionTime(58.5);api.ums_frozen=true;time+=5;assert.equal(api.UMS_GetMissionTime(),58.5);
api.ums_start=time;api.ums_frozen=false;time+=1;assert.equal(api.UMS_GetMissionTime(),59.5);
api.UMS_SetLoadingOverlay(9,true);api.UMS_SetLoadingOverlay(9,true);assert.equal(api.ums_overlayCount,1);
api.ums_maskHud(true);api.ums_maskHud(true);assert(!hud[1][0]&&!hud[15][3]&&!dialogs[1][9]);
api.ums_maskHud(false);assert(hud[1][0]&&hud[15][3]&&dialogs[1][9]);assert(!hud[15][0]&&!dialogs[15][9]);
api.UMS_SetLoadingOverlay(9,false);assert.equal(api.ums_overlayCount,0);
console.log('PASS: sparse keys, reset, rewind, frozen checkpoint time, per-slot HUD visibility and dialog removal');

