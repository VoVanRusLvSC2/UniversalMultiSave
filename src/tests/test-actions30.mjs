import {trackedSource} from "./tracked-source.mjs";
import {validateRows} from './bank-fixture.mjs';
// Execute the actual Galaxy helpers with deterministic native boundaries.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const table=new Map(), save=new Map(), skins=['','blue',''], modes=[], scales=[], heights=[];
let now=10;
const a={
  libA55E0401_gv_ums_src:1,libA55E0401_gv_ums_sec:2,
  UMSX_BankKeyExists:(_,s,k)=>k.startsWith('NameT')?save.has(k.slice(5)):/^[ISBCF]/.test(k)&&save.has(k.slice(1)),
  uxLayoutPending:false,uxSkipped:0,c_maxPlayers:3,c_uiModeConsole:2,uxMode30:[0,0,0],
  uxModeEnd30:[0,0,0],uxModePending30:[],uxSkin30:[],
  GameGetMissionTime:()=>now,UnitGetTag:u=>u.tag,IntToString:String,
  FixedToString:(v,n)=>Number(v).toFixed(n),StringToFixed:Number,StringToInt:Number,
  StringWord:(s,n)=>s.split(" ")[n-1],
  DataTableValueExists:(_,k)=>table.has(k),DataTableValueRemove:(_,k)=>table.delete(k),
  UnitSetScale:(u,...v)=>scales.push([u.tag,...v]),UnitSetHeight:(u,...v)=>heights.push([u.tag,...v]),
  PlayerGroupSingle:p=>[p],PlayerGroupHasPlayer:(pg,p)=>pg.includes(p),
  PlayerSkin:p=>skins[p],PlayerSetSkin:(p,s)=>skins[p]=s,
  UISetMode:(group,...args)=>modes.push([...group,...args]),
  UMS_GetMappedPlayer:p=>p===0?0:3-p,
};
for (const [t,fallback] of Object.entries({Int:0,Bool:false,Real:0,String:'',Fixed:0})){
 a['UMS_Save'+t]=(k,v)=>save.set(k,v);
 a['UMS_Load'+t]=k=>save.get(k)??fallback;
 a['DataTableSet'+t]=(_,k,v)=>table.set(k,v);
 a['DataTableGet'+t]=(_,k)=>table.get(k)??fallback;
}
function load(file,names) {
 const text=file===null ? trackedSource : fs.readFileSync(file,'utf8');
 for (const f of text.matchAll(/^(?:void|bool|string|fixed|int) (\w+)\(([^)]*)\) \{([\s\S]*?)^\}/gm)){
  if (names&&!names.includes(f[1]))continue;
  const code='function '+f[1]+'('+f[2].replace(/\w+ (\w+)/g,'$1')+'){'+f[3].replace(/^(\s*)(int|fixed|string|bool|playergroup|point) /gm,'$1let ').replaceAll('x/30','Math.trunc(x/30)')+'}';
  vm.runInNewContext(code,a);
 }
}
load('mod/VisualState.galaxy');
const u={tag:31};
a.UMSX_UnitSetScale(u,0,130,115);
a.UMSX_UnitSetHeight(u,5,0);
a.UMSX_UnitSetHeight(u,15,10);
a.UMSX_UISetMode([1],0,6);
a.UMSX_PlayerSetSkin(1,"green");
now=14;
a.UMSX_UnitVisualIO(u,'1',true);
a.UMSX_AudienceIO(true);
for(let i=0;i<20;i++){
 const next={tag:50+i};
 a.UMSX_UnitSetScale(next,222,110,120);
 a.UMSX_UnitSetHeight(next,0,0);
 a.UMSX_PlayerSetSkin(2,'yellow');
 now+=40;
 a.UMSX_UnitVisualIO(next,'1',false);
 assert.deepEqual(scales.at(-1),[next.tag,0,130,115]);
 assert.deepEqual(heights.slice(-2),[[next.tag,9,0],[next.tag,15,6]]);
 a.UMSX_AudienceIO(false);
 assert.equal(skins[2],"green");
 const count=modes.length;
 a.UMSX_ReleaseModes();a.UMSX_ReleaseModes();
 assert.equal(modes.length,count+(i===0?2:1));
 assert.deepEqual(modes.at(-1),[2,0,2]);
 if (i===0) assert.deepEqual(modes[count],[1,2,0]);
}
a.UMSX_UnitVisualIO(u,'noRecord',false);
assert.deepEqual(scales.at(-1),[31,100,100,100]);
assert.deepEqual(heights.at(-1),[31,0,0]);
console.log("PASS visual snapshot, remapped skin and fullscreen, 20 rewinds and absent state");
const entire={},left={},exploration=[];
Object.assign(a,{ums_track:true,ums_width:32,ums_height:1,ums_chunks:2,ums_cell:4,
 ums_bits:[[],[15,3],[7,0]],ums_scanned:[],ums_fogFill:[0,0,0],
 VisExploreArea:(...args)=>exploration.push(args),
 RegionGetBoundsMin:()=>[0,0],RegionGetBoundsMax:()=>[8,4],
 FixedToInt:Math.trunc, PointGetX:p=>p[0], PointGetY:p=>p[1],
 RegionEntireMap:()=>entire,RegionContainsPoint:(r,p)=>r===left&&p[0]<8,
 IntToFixed:x=>x,Point:(x,y)=>[x,y],c_fillTypeFogged:0,VisFillArea(){}});
load('mod/Fog.galaxy',['ums_forgetSight']);
a.libA55E0401_gf_GuiForgetSight=a.ums_forgetSight;
a.UMSX_VisFillArea(1,left,2,false);
assert.deepEqual(a.ums_bits[1],[12,3]);
a.UMSX_VisFillArea(1,entire,2,false);
assert.deepEqual(a.ums_bits[1],[0,0]);assert.equal(a.ums_fogFill[1],3);
assert.deepEqual(a.ums_bits[2],[7,0]);
for(let trial=0;trial<100;trial++){
 a.UMSX_VisExploreArea(1,entire,true,false);
 assert.equal(a.ums_fogFill[1],1);
 a.UMSX_VisExploreArea(1,left,false,false);
 assert.deepEqual(a.ums_bits[1],[(1<<30)-4,3]);
 assert.equal(a.ums_fogFill[1],0);
 a.UMSX_VisExploreArea(1,entire,false,false);
 assert.deepEqual(a.ums_bits[1],[0,0]);
 a.UMSX_VisExploreArea(1,left,true,true);
 assert.deepEqual(a.ums_bits[1],[3,0]);
 assert.deepEqual(exploration.at(-1),[1,left,true,true]);
 assert.deepEqual(a.ums_bits[2],[7,0]);
}
assert.equal(exploration.length,400);
console.log("PASS explicit exploration and partial reset of full exploration x100");
console.log("PASS whole and partial regional visibility invalidate old sampled cells only for the recipient");

const placements=[];
const flags={};
Object.assign(a,{DialogControlGetType:()=>1,c_triggerControlTypeButton:1,c_triggerControlTypeImage:3,uxUnknown:0,
 DialogControlIsVisible:(id,p)=>flags[id+'v'+p]??true,
 DialogControlIsEnabled:(id,p)=>flags[id+'e'+p]??true,
 DialogControlSetEnabled:(id,g,v)=>flags[id+'e'+g]=v});
load(null,['UMSX_MarkFade','UMSX_Fade','UMSX_FadeIO','UMSX_FadeValue','UMSX_FadePayload','UMSX_ControlPayload','UMSX_Appearance','UMSX_ApplyRange','UMSX_Properties','UMSX_SeatFlags','UMSX_StandardControl','UMSX_UIFlags','UMSX_ApplyFlags','UMSX_Mismatch','UMSX_DialogControlSetEnabled']);
Object.assign(a,{
  c_playerTypeUser:1,c_playerStatusActive:1,PlayerType:()=>1,PlayerStatus:()=>1,
  DialogControlSetPosition:(id,g,...v)=>placements.push(['pos',id,...g,...v]),
  DialogControlSetPositionRelative:(id,g,...v)=>placements.push(['rel',id,...g,...v]),
  DialogControlSetSize:(id,g,...v)=>placements.push(['size',id,...g,...v]),
  DialogControlSetVisible:(id,g,v)=>{flags[id+'v'+g]=v;placements.push(['visible',id,...g,v])},
});
load(null,['UMSX_Key','UMSX_LayoutParent','UMSX_Position','UMSX_LayoutKey','UMSX_Layout','UMSX_DeferLayout','UMSX_DialogControlSetFullDialog',
  'UMSX_DialogControlSetPosition','UMSX_DialogControlSetPositionRelative',
  'UMSX_DialogControlSetSize','UMSX_DialogControlSetVisible']);
Object.assign(a,{c_triggerControlTypeLabel:2,c_triggerControlTypeEditBox:4,c_triggerControlTypeCheckBox:5,c_triggerControlTypeProgressBar:6,
 c_triggerControlTypeSlider:7,c_triggerControlTypeListBox:8,c_triggerControlTypePulldown:9,
 c_triggerControlPropertyEditText:21,c_triggerControlPropertyValue:10,c_triggerControlPropertyChecked:7});
load('ums_scenario/galaxy/LibraryLayout.galaxy');
a.UMSX_Key('panel',0,72);
a.UMSX_DialogControlSetPosition(73,[1],3,0,-12);
a.UMSX_DialogControlSetVisible(73,[1],false);
a.UMSX_DialogControlSetSize(73,[1],100,30);
a.UMSX_DialogControlSetPositionRelative(73,[2],4,72,5,10,20);
a.UMSL_Grid('grid',73,true);
a.UMSX_Key('panel',72,87);
placements.length=0;
flags['88e1']=false;
a.UMSL_Grid('grid',88,false);
assert.deepEqual(placements,[
 ['visible',88,2,false],['size',88,2,100,30],['pos',88,2,3,0,-12],['visible',88,1,true],['rel',88,1,4,87,5,10,20]
]);
assert.equal(flags['88e1'],true);
assert.equal(table.has('UMS.VerifyError'),false);
console.log("PASS library layout remaps two players, parent keys and negative offsets");

// Sparse startup slots need an explicit record even before a setter runs.
load('ums_scenario/galaxy/StartupGrid50.galaxy');
a.c_invalidDialogControlId=-1;
for(let i=0;i<100;i++){
 const empty=i%2===0?0:-1;
 assert.ok(a.UMSF50_GridCell("vacant",empty,1,0));
 assert.ok(a.UMSF50_GridCell("vacant",empty,1,1));
 assert.ok(a.UMSF50_GridCell("vacant",empty,1,2));
 assert.equal(a.UMSF50_GridCell("vacant",73,1,1),false);
 assert.equal(a.UMSF50_GridCell("vacant",empty===0?-1:0,1,1),false);
}
assert.ok(a.UMSF50_GridCell("grid",73,1,0));
assert.ok(a.UMSF50_GridCell("grid",88,1,1));
assert.ok(a.UMSF50_GridCell("grid",88,1,2));
assert.equal(a.UMSF50_GridCell("grid",0,1,1),false);
assert.equal(a.UMSF50_GridCell("grid",88,3,1),false);
for(const [key,value] of [["gridGridSlot50",0],["gridGridSeats",1<<17|1],["gridGridType",4],["gridg2",""]]){
 const saved=save.get(key);
 save.set(key,value);
 assert.equal(a.UMSF50_GridCell("grid",88,1,1),false,key);
 save.set(key,saved);
}
table.delete("UMS.Block");
table.delete("UMS.VerifyError");
console.log("PASS startup grid slots distinguish missing, zero, sentinel and wrong control types");

// The same logical column is published once for each page. Only the
// last control remains in the source array. Prior pages still receive IO.
{
 load('ums_scenario/galaxy/GridHistory50.galaxy');
 const originalType=a.DialogControlGetType, originalParent=a.DialogControlGetDialog;
 a.c_triggerControlTypePanel=12;
 a.DialogControlGetType=id=>id%10===1?12:1;
 a.DialogControlGetDialog=id=>Math.floor(id/100);
 const build=base=>{
   for(let page=0;page<6;page++){
     const host='panel_'+page, panel=base+page*10+1;
     assert.equal(a.UMSF50_GridClaim(host,'Dtop',base/100,false,panel),panel);
     assert.equal(a.UMSF50_GridClaim('column_2',host,panel,true,panel+1),panel+1);
   }
 };
 build(5000);
 for(let i=0;i<5;i++)a.UMSX_DialogControlSetVisible(5002+i*10,[1],i%2===0);
 assert.ok(a.UMSF50_GridHistory('column_2',5052,1,0));
 a.UMSL_Grid('column_2',5052,true);
 const initial=new Map(table);
 for(const key of initial.keys()) if(key.startsWith('UMS.grid.')||key.startsWith('UMS.key.panel_')||
     key.startsWith('UMS.key.column_'))table.delete(key);
 build(6000);
 for(let pass=0;pass<100;pass++){
   for(let i=0;i<5;i++)a.UMSX_DialogControlSetVisible(6002+i*10,[2],i%2!==0);
   assert.ok(a.UMSF50_GridHistory('column_2',6052,1,1));
   assert.ok(a.UMSF50_GridHistory('column_2',6052,1,3));
   a.UMSL_Grid('column_2',6052,false);
   assert.ok(a.UMSF50_GridHistory('column_2',6052,1,2));
   for(let i=0;i<5;i++)assert.equal(flags[(6002+i*10)+'v2'],i%2===0);
 }
 for(const [map,key,value] of [[table,'UMS.key.panel_1G1',6021],[save,'column_2G1Host','panel_2G1'],
     [save,'column_2GridCount50',2],[table,'UMS.key.column_2G2',0],[table,'UMS.key.column_2G2',6022]]){
   const old=map.get(key);
   map.set(key,value);
   assert.equal(a.UMSF50_GridHistory('column_2',6052,1,1),false);
   map.set(key,old);
 }
 // The same declared owner can point to more than one live dialog.
 // Each new game gets unrelated engine IDs. A split or merge must fail
 // preflight even if each control still belongs to its local parent.
 const grouped=(base,split)=>{
   for(const key of [...table.keys()])if(key.startsWith('UMS.grid.'))table.delete(key);
   const other=split?base+100:base;
   a.UMSF50_GridClaim('left','Dshared',base/100,false,base+2);
   a.UMSF50_GridClaim('right','Dshared',other/100,false,other+3);
   return other+3;
 };
 assert.equal(a.UMSF50_GridCount('column_2'),6);
 for(const split of [true,false]){
   const current=grouped(7000,split);
   assert.ok(a.UMSF50_GridHistory('right',current,1,0));
   a.UMSL_Grid('right',current,true);
   assert.ok(a.UMSF50_GridHistory('right',grouped(8000,split),1,1));
   assert.equal(a.UMSF50_GridHistory('right',grouped(9000,!split),1,1),false);
 }
 table.delete('UMS.Block');
 a.DialogControlGetType=originalType;
 a.DialogControlGetDialog=originalParent;
 placements.length=0;
 console.log("PASS six panel generations, remapped IDs and seats, prior controls x100 and damaged owners");
}

// Corrupt the late seat. The first player must not receive geometry or flags.
const originalGridRow=save.get('gridg2');
for(const row of ['','15 1 32','15 1 0 blank','14 0 0','1 0','4 0','16 0','15 2','2 0']){
 save.set('gridg2',row);
 placements.length=0;
 flags['88e2']=false;
 a.UMSL_Grid('grid',88,false);
 assert.match(table.get('UMS.VerifyError')??'',/Invalid grid row gridg2/,row);
 assert.equal(placements.length,0);
 assert.equal(flags['88e2'],false);
 table.delete('UMS.VerifyError');
}
save.set('gridg2',originalGridRow);
console.log('PASS invalid compact flags and truncated grid geometry rejected before either seat changes');

// The highest valid seat must fit the signed Galaxy integer, including
// the in-flight marker. New players must not inherit an absent seat.
{
 const oldMax=a.c_maxPlayers,oldStatus=a.PlayerStatus,oldMap=a.UMS_GetMappedPlayer;
 const oldSave=a.UMS_SaveBool,oldLoad=a.UMS_LoadBool;
 a.UMS_SaveBool=(k,v)=>oldSave('B'+k,v);
 a.UMS_LoadBool=k=>oldLoad('B'+k);
 a.uxReplayed=0; a.uxHeld=false;
 a.c_maxPlayers=16;
 a.PlayerStatus=p=>p===15?1:0;
 table.set('UMS.fade.990.15',75);
 table.set('UMS.fade.990.15E',now+2);
 table.set('UMS.fade.990.15D',4);
 a.UMSL_Grid('lastSeat',990,true);
 assert.equal(save.get('lastSeatGridSeats'),1+(1<<15)+(1<<30));
 a.PlayerStatus=oldStatus;
 a.UMS_GetMappedPlayer=p=>p;
 a.DialogControlFadeTransparency=()=>{};
 placements.length=0;
 a.UMSL_Grid('lastSeat',991,false);
 assert.deepEqual(placements,[['visible',991,15,true]]);
 assert.equal(table.has('UMS.VerifyError'),false);
 a.c_maxPlayers=oldMax;
 a.UMS_GetMappedPlayer=oldMap;
 a.UMS_SaveBool=oldSave; a.UMS_LoadBool=oldLoad;
}

// Separate bank namespaces for the boolean marker and the real target.
{
 const oldSave=a.UMS_SaveBool,oldLoad=a.UMS_LoadBool,clock=now;
 const curves=[];
 a.UMS_SaveBool=(k,v)=>oldSave('B'+k,v);
 a.UMS_LoadBool=k=>oldLoad('B'+k);
 a.uxReplayed=0;
 a.DialogControlFadeTransparency=(id,g,t,v)=>curves.push([id,...g,t,v]);
 load(null,['UMSX_HoldControl']);
 a.UMSX_Fade(770,[2],8,80);
 now+=2;
 a.UMSL_Grid('curve',770,true);
 assert.equal(save.get('curveg2Tweennow'),20);
 assert.equal(save.get('curveg2Tweenleft'),6);
 for(const key of ['curveg2Tweennow','curveg2Tweenleft','curveg2TweenF','Bcurveg2TweenF']){
  const value=save.get(key);
  save.delete(key);
  curves.length=placements.length=0;
  a.UMSL_Grid('curve',771,false);
  assert.match(table.get('UMS.VerifyError'),/Missing grid fade/);
  assert.equal(curves.length+placements.length,0);
  table.delete('UMS.VerifyError');
  save.set(key,value);
 }
 for(let i=0;i<100;i++){
  now+=10;
  a.UMSX_Fade(771,[2],5,30);
  curves.length=0;
  a.uxHeld=true;
  a.UMSL_Grid('curve',771,false);
  assert.deepEqual(curves,[[771,2,0,0],[771,1,0,20]]);
  a.uxHeld=false;
  a.UMSX_HoldControl(771,false);
  assert.deepEqual(curves.slice(2),[[771,1,6,80]]);
 }
 assert.equal(a.uxReplayed,100);
 save.delete('curveGridSeats');
 curves.length=0;
 a.UMSL_Grid('curve',771,false);
 assert.equal(curves.length,0);
 now=clock;
 a.UMS_SaveBool=oldSave;
 a.UMS_LoadBool=oldLoad;
 console.log('PASS library fade x100, mapped player, resume after hold, future reset, missing payload and legacy rows');
}

// A fresh standard control hasn't had a FullDialog property written yet.
// Only undo later writes on the affected mapped player, never XML defaults.
const fills=[];
a.DialogControlSetFullDialog=(id,pg,value)=>fills.push([id,...pg,value]);
a.UMSX_DialogControlSetFullDialog(88,[2],true);
a.UMSL_Grid("grid",88,false);
assert.deepEqual(fills,[[88,2,true],[88,2,false]]);
assert.equal(table.has("UMS.pos.88.2F"),false);
table.set("UMS.xml.88","frame");
a.UMSX_DialogControlSetFullDialog(88,[2],true);
a.UMSL_Grid("grid",88,false);
assert.equal(fills.length,3);
table.delete("UMS.xml.88");
a.UMSX_Layout("fullBefore",88,2,true);
a.UMSX_DialogControlSetFullDialog(88,[2],false);
a.UMSX_Layout("fullBefore",88,2,false);
assert.deepEqual(fills.at(-1),[88,2,true]);
table.delete("UMS.pos.88.2F");
console.log("PASS full dialog rollback distinguishes default, explicit and template state");

// Registering B second must not erase the new reverse mapping for A.
a.UMSX_Key("A",0,301);
a.UMSX_Key("B",0,302);
for(let i=0;i<100;i++){
 const x=301+i%2,y=603-x;
 a.UMSX_Key("A",x,y);
 a.UMSX_Key("B",y,x);
 assert.equal(table.get("UMS.id."+y),"A");
 assert.equal(table.get("UMS.id."+x),"B");
 a.UMSX_DialogControlSetPositionRelative(303,[1],4,y,5,-12,8);
 a.UMSX_Layout("swap"+i,303,1,true);
 assert.equal(save.get("swap"+i+"rel"),"A");
}
console.log("PASS reverse control bindings survive 100 ID swaps");

load(null,['UMSX_RawGeometry']);
Object.assign(a,{
 DialogControlGetWidth:(_,p)=>p*30,DialogControlGetHeight:()=>0,
 DialogControlGetAnchor:()=>4,DialogControlGetRelativeControl:(_,p)=>p===2?87:0,
 DialogControlGetRelativeAnchor:(_,p)=>{assert.equal(p,2);return 5},
 DialogControlGetOffsetX:(_,p)=>-20*p,DialogControlGetOffsetY:()=>0,
 DialogControlIsFullDialog:()=>false
});
a.UMSX_RawGeometry(402);
a.UMSL_Grid("raw",402,true);
a.UMSX_Key("panel",87,89);
for(let i=0;i<100;i++){
 a.UMSX_DialogControlSetSize(402,[1,2],500,500);
 a.UMSX_DialogControlSetPosition(402,[1,2],7,1,1);
 a.UMSX_DialogControlSetFullDialog(402,[1,2],true);
 placements.length=0;
 a.UMSL_Grid("raw",402,false);
 assert.deepEqual(placements.filter(v=>v[0]!=="visible"),[
  ["size",402,2,30,0],["pos",402,2,4,-20,0],
  ["size",402,1,60,0],["rel",402,1,4,89,5,-40,0]
 ]);
 assert.deepEqual(fills.slice(-2),[[402,2,false],[402,1,false]]);
}
placements.length=0;
console.log("PASS raw geometry to library grid x100, mapped seats, parent replacement and zero height");

load('ums_scenario/galaxy/ForgetControl.galaxy');
Object.assign(a,{PlayerType:()=>1,c_playerTypeUser:1});
for(let i=0;i<100;i++){
 a.UMSX_Key('main',0,405);
 a.UMSX_Key('alt',0,405);
 a.UMSX_Key('alt',405,405);
 a.UMSX_Key('alt',0,405);
 a.UMSX_Key('middle',0,405);
 a.UMSX_Key('tail',0,405);
 a.UMSX_Key('middle',405,0);
 a.UMSX_Key('tail',405,0);
 a.UMSX_Key('alt',405,406);
 assert.equal(table.get('UMS.id.405'),'main');
 a.UMSX_Key('third',0,405);
 a.UMSL47_ForgetControl(405);
 assert(!table.has('UMS.id.405')&&!table.has('UMS.key.main')&&!table.has('UMS.key.third'));
 assert.equal(table.get('UMS.key.alt'),406);
 a.UMSX_Key('third',405,405);
 assert.equal(table.get('UMS.id.405'),'third');
 a.UMSX_Key('third',405,0);
 a.UMSL47_ForgetControl(406);
}
console.log("PASS reused control clears all previous aliases and retains moved parent x100");

// A later constructor can reuse the parent's number before capture.
// Current geometry belongs to the surviving child, not to the new alias.
{
 const oldGet=a.DialogControlGetRelativeControl;
 for(let i=0;i<100;i++){
  a.UMSX_Key('oldParent',0,802);
  a.UMSX_Key('otherParent',0,803);
  a.UMSX_DialogControlSetPositionRelative(801,[1],2,802,7,17,18);
  a.UMSX_DialogControlSetPositionRelative(801,[2],3,803,6,19,20);
  a.UMSL47_ForgetControl(802);
  a.UMSX_Key('foreign',0,802);
  const key='reused'+i;
  let reads=0;
  a.DialogControlGetRelativeControl=(id,p)=>{
   assert.equal(id,801);assert.equal(p,1);reads++;
   return i%2===0?0:803;
  };
  a.DialogControlGetRelativeAnchor=()=>5;
  a.UMSX_Layout(key,801,1,true);
  assert.equal(save.get(key+'rel'),i%2===0?undefined:'otherParent');
  assert.equal(save.get(key+'pos'),'4 '+(i%2===0?0:5)+' -20 0');
  a.UMSX_Layout(key+'side',801,2,true);
  assert.equal(save.get(key+'siderel'),'otherParent');
  assert.equal(save.get(key+'sidepos'),'3 6 19 20');
  assert.equal(reads,1);
  a.UMSX_DialogControlSetPositionRelative(801,[1],1,802,3,7,8);
  a.UMSX_Layout(key+'fresh',801,1,true);
  assert.equal(save.get(key+'freshrel'),'foreign');
  table.set('UMS.ctor.801',1);
  a.UMSX_Layout(key+'native',801,1,true);
  assert.equal(save.get(key+'nativefull'),1);
  table.set('UMS.xml.801','custom');
  a.UMSX_Layout(key+'xml',801,1,true);
  assert(!save.has(key+'xmlfull'));
  table.delete('UMS.xml.801');
  table.delete('UMS.ctor.801');
  assert.equal(reads,1);
  a.UMSL47_ForgetControl(802);
 }
 // A replacement is not proven by a getter echoing the same integer.
 a.UMSX_DialogControlSetPositionRelative(801,[1],2,802,0,0,0);
 a.UMSL47_ForgetControl(802);
 a.UMSX_Key('unrelated',0,802);
 a.DialogControlGetRelativeControl=()=>802;
 a.UMSX_Layout('ambiguous',801,1,true);
 assert.match(table.get('UMS.Block'),/Unresolved replacement anchor ambiguous P1/);
 assert(!save.has('ambiguousrel'));
 table.delete('UMS.Block');
 table.set('UMS.xml.801','custom');
 a.DialogControlGetRelativeControl=()=>assert.fail('template getter');
 a.UMSX_Layout('xmlAnchor',801,1,true);
 assert.match(table.get('UMS.Block'),/Retired template anchor xmlAnchor P1/);
 table.delete('UMS.Block');
 table.set('UMS.pos.801.1F',true);
 a.UMSX_Layout('stretched',801,1,true);
 assert.equal(save.get('stretchedfull'),2);
 assert(!save.has('stretchedrel')&&!table.has('UMS.Block'));
 table.delete('UMS.xml.801');
 table.delete('UMS.pos.801.1F');
 // c_anchorTopLeft is zero. Losing its key must never turn it into
 // a valid absolute placement. Legacy rows still load when intact.
 a.UMSX_DialogControlSetPositionRelative(801,[1],2,802,0,0,0);
 a.UMSX_Layout('corner',801,1,true);
 assert.equal(save.get('cornerrel'),'unrelated');
 placements.length=0;
 a.UMSX_Layout('corner',801,1,false);
 assert.deepEqual(placements,[['rel',801,1,2,802,0,0,0]]);
 save.delete('cornerrel');
 placements.length=0;
 a.UMSX_Layout('corner',801,1,false);
 assert.equal(placements.length,0);
 assert.match(table.get('UMS.VerifyError'),/layout.*corner P1/);
 table.delete('UMS.VerifyError');
 save.set('cornerrel','unrelated');
 save.set('cornerpos','2 0 0 0');
 a.UMSX_Layout('corner',801,1,false);
 assert.deepEqual(placements,[['rel',801,1,2,802,0,0,0]]);
 a.UMSL47_ForgetControl(802);
 a.DialogControlGetRelativeControl=oldGet;
 a.UMSL47_ForgetControl(801);
 a.UMSL47_ForgetControl(803);
}
console.log('PASS recycled parent sampled from surviving child only, detached and moved anchors x100');

// Compare the runtime tables with a simple forward map. The old ID passed
// by the registry deliberately lags behind retirement and reuse.
const expected=new Map(),registered=new Map();
let seed=12345;
function sample(limit){
 seed=(Math.imul(seed,1664525)+1013904223)>>>0;
 return Math.floor(seed*limit/4294967296);
}
for(let step=0;step<4096;step++){
 const id=500+sample(8),key='r'+sample(40);
 if(sample(5)===0){
  a.UMSL47_ForgetControl(id);
  for(const [k,v] of expected) if(v===id) expected.delete(k);
 }else{
  const next=sample(6)===0?0:id;
  a.UMSX_Key(key,registered.get(key)||0,next);
  registered.set(key,next);
  if(next)expected.set(key,next);else expected.delete(key);
 }
 const visited=new Set();
 for(let n=500;n<508;n++){
  let k=table.get('UMS.id.'+n);
  while(k!==undefined){
   assert(!visited.has(k),'loop or duplicate '+k);
   visited.add(k);
   assert.equal(expected.get(k),n);
   assert.equal(table.get('UMS.key.'+k),n);
   k=table.get('UMS.alias.'+k);
  }
 }
 assert.equal(visited.size,expected.size);
 for(const k of registered.keys())if(!expected.has(k)){
  assert(!table.has('UMS.alias.'+k));
  assert(!table.has('UMS.key.'+k));
 }
}
console.log("PASS 4096 mixed control registration, move, retirement and ID reuse operations");

const grayWrites=[];
Object.assign(a,{
  UMSX_libNtve_gf_SetDialogItemDesaturated(id,value,pg){grayWrites.push([id,value,...pg])},
  DataTableSetString(_,k,v){table.set(k,v)}
});
table.set("UMS.ui.88.2Gray",true);
a.UMSL_Grid("grid",88,false);
assert.deepEqual(grayWrites,[[88,false,2]]);
assert.equal(table.has("UMS.ui.88.2Gray"),false);
table.set("UMS.ui.73.1Gray",true);
a.UMSL_Grid("gridBought",73,true);
a.UMSL_Grid("gridBought",88,false);
assert.deepEqual(grayWrites.at(-1),[88,true,2]);
a.DialogControlGetType=()=>3;
a.UMSL_Grid("gridBought",88,false);
assert.match(table.get("UMS.VerifyError"),/Grid control type mismatch/);
assert.equal(grayWrites.length,2);
a.DialogControlGetType=()=>1;
table.delete("UMS.VerifyError");
console.log("PASS grid restores changed desaturation, rejects different widget kinds before applying properties");

// Model typed bank values separately. Galaxy allows I<key> and S<key> together.
const tech=new Map(), baseline=new Map(), slots=new Map();
Object.assign(a,{uxTechCount:0,AbilityCommand:(link,cmd)=>link+'/'+cmd,
 AbilityCommandGetAbility:cmd=>cmd.split('/')[0],AbilityCommandGetCommand:cmd=>+cmd.split('/')[1]});
for(const t of ['String','Int']){
 a['UMS_Save'+t]=(k,v)=>slots.set(t+k,v);
 a['UMS_Load'+t]=k=>slots.get(t+k)??(t==='Int'?0:'');
}
for(const type of ['Ability','Unit','Upgrade','Behavior']){
 a['TechTree'+type+'Allow']=(p,link,allowed)=>tech.set([type,p,link].join(),allowed);
 a['TechTree'+type+'IsAllowed']=(p,link)=>tech.get([type,p,link].join())??baseline.get([type,p,link].join())??true;
}
load(null,['UMSX_TechTreeSetProduceCap','UMSX_RestoreProduceCap','UMSX_TechIO','UMSX_TechTrack','UMSX_TechRead','UMSX_TechSet',
 'UMSX_TechTreeAbilityAllow','UMSX_TechTreeUnitAllow','UMSX_TechTreeUpgradeAllow',
 'UMSX_TechTreeBehaviorAllow','UMSX_TechTreeSpecificRequirementEnable',
 'UMSX_TechTreeRequirementsEnable','UMSX_TechTreeRestrictionsEnable']);
for(const type of ['Requirements','Restrictions']){
 a['TechTree'+type+'Enable']=(p,v)=>tech.set([type,p].join(),v);
 a['TechTree'+type+'Enabled']=p=>tech.get([type,p].join())??true;
}
a.TechTreeSpecificRequirementEnable=(p,link,v)=>tech.set(['Requirement',p,link].join(),v);
a.TechTreeSpecificRequirementEnabled=(p,link)=>tech.get(['Requirement',p,link].join())??true;
baseline.set('Unit,2,Marine',false);
a.UMS_GetMappedPlayer=p=>p;
a.UMSX_TechIO(true);
const empty=new Map(slots);
a.UMSX_TechTreeUnitAllow(2,'Marine',true);
a.UMSX_TechTreeAbilityAllow(1,'Train/3',false);
a.UMSX_TechTreeAbilityAllow(1,'Train/7',false);
a.UMSX_TechTreeAbilityAllow(1,'Train/7',true);
a.UMSX_TechTreeUpgradeAllow(1,'Infantry',false);
a.UMSX_TechTreeBehaviorAllow(1,'Infantry',false);
a.UMSX_TechTreeSpecificRequirementEnable(2,'Infantry',false);
a.UMSX_TechTreeRequirementsEnable(1,false);
a.UMSX_TechTreeRestrictionsEnable(2,false);
a.UMSX_TechIO(true);
assert.equal(a.uxTechCount,8);
const purchased=new Map(slots);
const restore=bank=>{slots.clear();for(const [k,v] of bank)slots.set(k,v);a.UMSX_TechIO(false)};
for(let i=0;i<100;i++){
 restore(empty);
 assert(a.TechTreeBehaviorIsAllowed(1,'Infantry'));
 assert(a.TechTreeSpecificRequirementEnabled(2,'Infantry'));
 assert(a.TechTreeRequirementsEnabled(1));
 assert(a.TechTreeRestrictionsEnabled(2));
 assert(!a.TechTreeUnitIsAllowed(2,'Marine'));
 assert(a.TechTreeAbilityIsAllowed(1,'Train/3'));
 assert(a.TechTreeUpgradeIsAllowed(1,'Infantry'));
 restore(purchased);
 assert(!a.TechTreeBehaviorIsAllowed(1,'Infantry'));
 assert(!a.TechTreeSpecificRequirementEnabled(2,'Infantry'));
 assert(!a.TechTreeRequirementsEnabled(1));
 assert(!a.TechTreeRestrictionsEnabled(2));
 assert(a.TechTreeUnitIsAllowed(2,'Marine'));
 assert(!a.TechTreeAbilityIsAllowed(1,'Train/3'));
 assert(a.TechTreeAbilityIsAllowed(1,'Train/7'));
 assert(!a.TechTreeUpgradeIsAllowed(1,'Infantry'));
}
tech.clear();table.clear();a.uxTechCount=0;
a.UMS_GetMappedPlayer=p=>3-p;
restore(purchased);
assert(!a.TechTreeAbilityIsAllowed(2,'Train/3'));
assert(!a.TechTreeBehaviorIsAllowed(2,'Infantry'));
assert(!a.TechTreeSpecificRequirementEnabled(1,'Infantry'));
assert(!a.TechTreeRequirementsEnabled(2));
assert(!a.TechTreeRestrictionsEnabled(1));
assert(a.TechTreeRequirementsEnabled(1));
assert(a.TechTreeRestrictionsEnabled(2));
assert(a.TechTreeAbilityIsAllowed(1,'Train/3'));
assert(!a.TechTreeUpgradeIsAllowed(2,'Infantry'));
restore(empty);
assert(a.TechTreeUpgradeIsAllowed(2,'Infantry'));
assert(!table.has('UMS.VerifyError'));
const invalidKind=new Map(purchased);
invalidKind.delete('IntXT7K');
restore(invalidKind);
assert.match(table.get('UMS.VerifyError'),/Invalid technology kind XT7/);
table.delete('UMS.VerifyError');
a.TechTreeUpgradeAllow=()=>{};
restore(purchased);
assert.match(table.get('UMS.VerifyError'),/Infantry P2 Allowed/);
console.log('PASS technology permissions, first-write baseline, command indices, 100 cycles, fresh session and failed readback');

// Exercise a larger permission registry than the observed map call inventories.
// Include repeated writes, a smaller earlier snapshot, and a fresh session.
a.TechTreeUpgradeAllow=(p,link,v)=>tech.set(['Upgrade',p,link].join(),v);
const clearPermissions=()=>{
 tech.clear();table.clear();a.uxTechCount=0;slots.clear();
};
clearPermissions();
a.UMS_GetMappedPlayer=p=>p;
const many=4096;
for(let i=0;i<many;i++){
 const p=1+(i%2), link='Large'+i;
 a.UMSX_TechTreeUnitAllow(p,link,true);
 a.UMSX_TechTreeUnitAllow(p,link,false);
 if(i===2)a.UMSX_TechIO(true);
}
assert.equal(a.uxTechCount,many);
const small=new Map(slots);
a.UMSX_TechIO(true);
const large=new Map(slots);
clearPermissions();
a.UMS_GetMappedPlayer=p=>3-p;
for(let i=0;i<3;i++){
 restore(large);
 assert.equal(a.uxTechCount,many);
 for(let j=0;j<many;j++)assert(!a.TechTreeUnitIsAllowed(2-j%2,'Large'+j));
 restore(small);
 for(let j=0;j<many;j++)assert.equal(a.TechTreeUnitIsAllowed(2-j%2,'Large'+j),j>=3);
 assert(!table.has('UMS.VerifyError'));
}
clearPermissions();
console.log('PASS 4096 unique technology permissions, duplicate writes, fresh handles and rewind to three entries');

// The technology fixture switches strings and integers to typed slots.
const basicExists=a.UMSX_BankKeyExists;
a.UMSX_BankKeyExists=(b,s,k)=>k.startsWith('S')?slots.has('String'+k.slice(1)):
 k.startsWith('I')?slots.has('Int'+k.slice(1)):basicExists(b,s,k);
const gridKind=a.DialogControlGetType;
a.BoolToInt=Number;
const liveInputs=new Map(), limits=new Map();
a.c_triggerControlPropertyMinValue=101;
a.c_triggerControlPropertyMaxValue=102;
a.UMSX_Control=(k,id)=>assert([155,156].includes(id)&&k.endsWith('Rows'));
for(const [kind,method,prop,first,next] of [[4,"String",21,"","future"],[5,"Bool",7,false,true],
 [6,"Fixed",10,0,20],[7,"Fixed",10,0.5,0.25],[8,"Selection",0,2,3],[9,"Selection",0,0,2]]){
 a.DialogControlGetType=()=>kind;
 const check=(id,k,p)=>{assert.equal(k,prop);assert(!table.has('UMS.xml.'+id));return id+':'+p};
 const rangeKey=(id,k,p)=>method==='Fixed' && (k===101 || k===102) ? id+':'+p+':'+k : '';
 const read=(id,k,p)=>rangeKey(id,k,p) ? limits.get(rangeKey(id,k,p)) : liveInputs.get(check(id,k,p));
 let writes=0;
 const write=(id,k,[p],value)=>{
  if(rangeKey(id,k,p)){limits.set(rangeKey(id,k,p),value);return;}
  writes++;liveInputs.set(check(id,k,p),value);
 };
 if(method==='Fixed')for(const p of [1,2]){
  limits.set(rangeKey(155,101,p),-p);
  limits.set(rangeKey(155,102,p),100*p);
 }
 if(prop){
  a['DialogControlGetPropertyAs'+method]=read;
  a['UMSX_DialogControlSetPropertyAs'+method]=write;
 }else{
  a.DialogControlGetSelectedItem=(id,p)=>read(id,0,p);
  a.DialogControlGetItemCount=()=>4;
  a.DialogControlSelectItem=(id,g,v)=>write(id,0,g,v);
  a.DialogControlClearSelectedItem=(id,g)=>write(id,0,g,0);
 }
 liveInputs.set('155:1',first);liveInputs.set('155:2',next);
 // Exercise a live edit after a script setter, and compact-only seat 2.
 const bit=kind===4?128:kind===5?64:8;
 if(prop)table.set('UMS.ui.155.1Prop',bit);
 a.UMSL_Grid('input'+kind,155,true);
 table.delete('UMS.ui.155.1Prop');
 if(prop)assert.equal(a.UMS_LoadInt('input'+kind+'g1Prop')&bit,bit);
 for(let i=0;i<100;i++){
  liveInputs.set('156:2',next);liveInputs.set('156:1',first);
  a.UMSL_Grid('input'+kind,156,false);
  if(method==='Fixed')for(const p of [1,2]){
   assert.equal(read(156,101,p),-(3-p));
   assert.equal(read(156,102,p),100*(3-p));
  }
  assert.equal(liveInputs.get('156:2'),first);
  assert.equal(liveInputs.get('156:1'),next);
 }
 assert.equal(writes,200,'one input write per mapped seat, kind '+kind);
 if(prop){
  const field='input'+kind+'g1Input';
  const type=method==='Fixed'?'Real':method;
  a['UMS_Save'+type](field,next);
  a.UMSL_Grid('input'+kind,156,false);
  assert.match(table.get('UMS.VerifyError'),/Conflicting grid input/);
  assert.equal(writes,200);
  table.delete('UMS.VerifyError');
  a['UMS_Save'+type](field,first);
 }
 if(kind===5){
  const setter=a.UMSX_DialogControlSetPropertyAsBool;
  a.UMSX_DialogControlSetPropertyAsBool=()=>{};
  liveInputs.set('156:2',true);
  a.UMSX_Properties('input5g1','UMS.ui.156.2',156,2,[2],false);
  assert.match(table.get('UMS.VerifyError'),/input5g1 P2 Checked expected 0 got 1/);
  table.delete('UMS.VerifyError');
  a.UMSX_DialogControlSetPropertyAsBool=setter;
  liveInputs.set('156:2',first);
 }
 // The input marker is independently required by the seat manifest.
 const marker='input'+kind+'g2LiveInput';
 assert.equal(a.UMS_LoadBool(marker),true);
 a.UMS_SaveBool(marker,false);
 a.UMSL_Grid('input'+kind,156,false);
 assert.match(table.get('UMS.VerifyError'),/Missing grid input marker/);
 assert.equal(writes,200);
 table.delete('UMS.VerifyError');
 a.UMS_SaveBool(marker,true);
 // Dropping seat 2 must not partially restore the mapped first seat.
 const key='input'+kind+'g2Input';
 const target=method==='String'||!prop?slots:save;
 const slot=method==='String'?'String'+key:!prop?'Int'+key:key;
 assert(target.has(slot));
 const original=target.get(slot);
 target.delete(slot);
 liveInputs.set('156:2',next);
 a.UMSL_Grid('input'+kind,156,false);
 assert.match(table.get('UMS.VerifyError'),/Missing grid input/);
 assert.equal(liveInputs.get('156:2'),next);
 table.delete('UMS.VerifyError');
 target.set(slot,original);
 table.set('UMS.xml.157','template');
 a.UMSL_Grid('xml'+kind,157,true);
 a.UMSL_Grid('xml'+kind,157,false);
}
a.DialogControlGetItemCount=(id,p)=>p===2?1:4;
a.DialogControlGetType=()=>8;
a.UMSL_Grid("input8",156,false);
assert.match(table.get("UMS.VerifyError"),/Grid input mismatch input8g1 P2 type 8/);
table.delete("UMS.VerifyError");
a.DialogControlGetType=gridKind;
console.log("PASS library grid live edits, unchecked, zero progress, slider and selections x100 with XML excluded");

const full=[];
a.DialogControlSetFullDialog=(id,pg,v)=>full.push([id,...pg,v]);
a.UMSX_DialogControlSetFullDialog(501,[1],true);
a.UMSL_Grid("onlyFull",501,true);
full.length=0;
a.UMSL_Grid("onlyFull",502,false);
assert.deepEqual(full,[[502,2,true]]);
console.log("PASS full-dialog property without a position record survives grid remapping");

// Validate before switching away from a stretched control. A missing
// relative anchor cannot safely be interpreted as absolute placement.
const baselineFull=full.length;
for(const [row,ref,owner,stretch] of [
 ['9 0 2 3','',0,1],['-1 0 2 3','',0,1],
 ['8 9 2 3','parent',444,1],['0 -1 2 3','parent',444,1],
 ['1 4 2 3','unknown',0,1],['1 4 2 3','self',811,1],
 ['1 4 2 3','',0,1],['1 0 0','',0,1],['1 0 0 xyz','',0,1],
 ['1 0 0 0 extra','',0,1],['1 0 0 0','',0,3],['','parent',444,1]
]){
 placements.length=0;
 if(owner)a.UMSX_Key(ref,0,owner);
 a.UMS_SaveInt('childfull',stretch);
 a.UMS_SaveString('childpos',row);
 a.UMS_SaveString('childrel',ref);
 a.UMSX_Layout('child',811,2,false);
 assert.match(table.get('UMS.VerifyError')??'',/layout.*child P2/);
 assert.equal(placements.length,0);
 assert.equal(full.length,baselineFull);
 table.delete('UMS.VerifyError');
 if(owner)a.UMSX_Key(ref,owner,0);
}
console.log('PASS invalid anchor, dimensions and stretch fail before any layout setter');

load(null,['UMSX_DrainLayout','UMSX_BeginLayout','UMSX_EndLayout']);
const applied=[];
Object.assign(a,{uxLayoutCount:0,uxLayoutIds:[],uxLayoutNames:[],uxLayoutPlayers:[],
    c_timeReal:1,Wait(){},UMSX_Layout:(...args)=>applied.push(args)});
for(const size of [4095,4096,4097,9000]){
    a.UMSX_BeginLayout();
    for(let i=0;i<size;i++)a.UMSX_DeferLayout("ref"+i,i+1,i%2+1);
    assert.equal(applied.length,0);
    a.UMSX_EndLayout();
    assert.equal(applied.length,size);
    for(let i=0;i<size;i++)assert.deepEqual(applied[i],["ref"+i,i+1,i%2+1,false]);
    applied.length=0;
    assert.equal([...table.keys()].some(k=>k.startsWith("UMS.deferUI.")),false);
}
a.UMSX_BeginLayout();
for(let i=0;i<4200;i++)a.UMSX_DeferLayout("stale",99,1);
a.UMSX_BeginLayout();
a.UMSX_DeferLayout("replacement",100,2);
a.UMSX_EndLayout();
a.UMSX_DeferLayout("outside",101,1);
assert.deepEqual(applied,[["replacement",100,2,false],["outside",101,1,false]]);
assert.equal([...table.keys()].some(k=>k.startsWith("UMS.deferUI.")),false);
console.log("PASS deferred layout 4095/4096/4097/9000 placements with stale batch disposal and immediate fallback");

// A parent rebuild may retire an already queued child, including during
// the yield between pages. Reusing the number must not authorize old rows.
for(const boundary of [0,512,4096]){
 applied.length=0;
 a.UMSX_BeginLayout();
 for(let i=0;i<boundary;i++)a.UMSX_DeferLayout('peer'+i,901,1);
 a.UMSX_DeferLayout('retired',902,2);
 const recycle=()=>{
  a.UMSL47_ForgetControl(902);
  a.UMSX_DeferLayout('replacement',902,2);
 };
 if(!boundary)recycle();
 a.Wait=()=>{if(applied.length===boundary)recycle()};
 a.UMSX_EndLayout();
 assert.equal(applied.length,boundary);
 assert.match(table.get('UMS.VerifyError')??'',/Retired deferred UI.*retired/);
 table.delete('UMS.VerifyError');
 assert(![...table.keys()].some(k=>k.startsWith('UMS.deferUI.')));
 a.Wait=()=>{};
 applied.length=0;
 a.UMSX_BeginLayout();
 a.UMSX_DeferLayout('fresh',902,2);
 a.UMSX_EndLayout();
 assert.deepEqual(applied,[['fresh',902,2,false]]);
}
applied.length=0;
table.set('UMS.VerifyError','original failure');
a.UMSX_BeginLayout();
a.UMSX_DeferLayout('unreachable',88,1);
a.UMSX_EndLayout();
assert.equal(table.get('UMS.VerifyError'),'original failure');
assert.equal(applied.length,0);
table.delete('UMS.VerifyError');
console.log('PASS retired layout targets at row 0, yield and spill boundary, cleanup and fresh retry');

// Keep the coordinates and the original native invocation independent of future moves.
const subscriptions=[];
Object.assign(a,{
 TriggerGetFunction:t=>t.name,
 TriggerAddEventUnitRangePoint:(...args)=>subscriptions.push(args),
 PointGetX:q=>q.x,PointGetY:q=>q.y
});
a.DataTableSetTrigger=a.DataTableSetString;
a.DataTableGetTrigger=a.DataTableGetString;
load(null,["UMSX_TriggerAddEventUnitRangePoint","UMSX_RangeSnapshot"]);
const rangeSource=file=>fs.readFileSync("ums_scenario/galaxy/RangePoint"+file+".galaxy","utf8")
 .replaceAll("@callback","Gate").replaceAll("@count","1");
vm.runInNewContext("function saveGate(k){"+rangeSource("Save")+"}function sameGate(k){"+
 rangeSource("Check")+"return true;}",a);
let gate;
for(let i=0;i<100;i++){
 gate={name:"Gate"};
 const center={x:-0.25,y:i+0.125};
 const k="range"+i;
 a.UMSX_TriggerAddEventUnitRangePoint(gate,null,center,1.25,true);
 assert.deepEqual(subscriptions.at(-1),[gate,null,center,1.25,true]);
 center.y=0;
 a.saveGate(k);
 assert(a.sameGate(k));
 const original={x:-0.25,y:i+0.125};
 for(const [q,r,b] of [[center,1.25,true],[original,0.5,true],[original,1.25,false]]){
  a.UMSX_TriggerAddEventUnitRangePoint({name:"Gate"},null,q,r,b);
  assert(!a.sameGate(k));
 }
 table.delete("UMS.range.Gate.0");
 assert(!a.sameGate(k));
 a.UMSX_TriggerAddEventUnitRangePoint(gate,null,original,1.25,true);
 assert(a.sameGate(k));
}
assert.equal(subscriptions.length,500);
console.log("PASS range center captured once, missing registration, changed radius, direction and fresh sessions x100");

function pair(reverse){
 const owner={name:"Two"};
 for (const x of (reverse?[2,1]:[1,2])) a.UMSX_TriggerAddEventUnitRangePoint(owner,null,{x,y:1},0.5,true);
}
pair(false);
assert(a.UMSX_RangeSnapshot("pair","Two",2,true));
pair(true);
assert(!a.UMSX_RangeSnapshot("pair","Two",2,false));
pair(false);
assert(a.UMSX_RangeSnapshot("pair","Two",2,false));
assert(!a.UMSX_RangeSnapshot("pair","Two",1,false));
console.log("PASS multi-point registration preserves order and rejects missing and exchanged subscriptions");

const caps=new Map();
table.clear();tech.clear();slots.clear();a.uxTechCount=0;
a.UMS_GetMappedPlayer=p=>p;
a.TechTreeSetProduceCap=(p,link,cat,cap)=>caps.set([p,link,cat].join(),cap);
a.TechTreeGetProduceCap=(p,link,cat)=>caps.get([p,link,cat].join())??-1;
a.UMSX_TechIO(true);
const beforeCaps=new Map(slots);
a.UMSX_TechTreeSetProduceCap(1,'Marine',0,7);
a.UMSX_TechTreeSetProduceCap(1,'Marine',0,0);
a.UMSX_TechTreeSetProduceCap(1,'Marine',1,21);
a.UMSX_TechTreeSetProduceCap(2,'Marine',0,3);
a.UMSX_TechIO(true);
assert.equal(a.uxTechCount,3);
const afterCaps=new Map(slots);
for(const snapshot of [empty,purchased,beforeCaps,afterCaps]){
 validateRows([...snapshot].map(([key,value])=>[key.replace(/^Int/,'I').replace(/^String/,'S'),value]));
}
console.log("PASS actual technology and cap writer output accepted by both bank validation paths");
for(let n=0;n<100;n++){
 restore(beforeCaps);
 assert.equal(a.TechTreeGetProduceCap(1,'Marine',0),-1);
 assert.equal(a.TechTreeGetProduceCap(1,'Marine',1),-1);
 restore(afterCaps);
 assert.equal(a.TechTreeGetProduceCap(1,'Marine',0),0);
 assert.equal(a.TechTreeGetProduceCap(1,'Marine',1),21);
 assert.equal(a.TechTreeGetProduceCap(2,'Marine',0),3);
}
table.clear();caps.clear();a.uxTechCount=0;a.UMS_GetMappedPlayer=p=>3-p;
restore(afterCaps);
assert.equal(a.TechTreeGetProduceCap(2,'Marine',0),0);
assert.equal(a.TechTreeGetProduceCap(2,'Marine',1),21);
assert.equal(a.TechTreeGetProduceCap(1,'Marine',0),3);
assert(!table.has('UMS.VerifyError'));
for(const value of ['', '1', '0 1 extra','abc 0']){
 const bad=new Map(afterCaps);
 bad.set('StringXT2Cap',value);
 restore(bad);
 assert.match(table.get('UMS.VerifyError'),/production limit/);
 table.delete('UMS.VerifyError');
}
a.TechTreeSetProduceCap=()=>{};
restore(afterCaps);
assert.match(table.get('UMS.VerifyError'),/Production cap/);
console.log('PASS production caps retain zero, category, initial value, remapping x100 and reject malformed rows or failed writes');

// A raw image can be checkpointed before its first blend setter.
load(null,['UMSX_ObserveInt','UMSX_DialogControlSetPropertyAsInt']);
const blends=[null,0,6];
let reads=0;
Object.assign(a,{
 c_maxPlayers:3,PlayerType:()=>1,c_playerTypeUser:1,PlayerStatus:()=>1,c_playerStatusActive:1,
 c_triggerControlPropertyRotation:11,c_triggerControlPropertyImageType:12,
 c_triggerControlPropertyBlendMode:30,c_triggerControlPropertyRenderPriority:13,
 c_triggerControlPropertyRenderType:14,c_triggerControlPropertyHotkey:15,c_triggerControlPropertyAllowedButtons:16,
 DialogControlGetType:()=>a.c_triggerControlTypeImage,
 DialogControlGetPropertyAsInt(id,prop,p){
   assert.equal(id,850);assert.equal(prop,30);reads++;return blends[p];
 },
 DialogControlSetPropertyAsInt(id,prop,pg,value){
   assert.equal(id,850);assert.equal(prop,30);for(const p of pg)blends[p]=value;
 }
});
table.set("UMS.xml.851","template");
a.UMSX_RawGeometry(851);
a.UMSX_RawGeometry(850);
assert.equal(reads,2);
for(let p=1;p<=2;p++)a.UMSX_Properties("blend"+p,"UMS.ui.850."+p,850,p,[p],true);
for(let n=0;n<100;n++){
 a.UMSX_DialogControlSetPropertyAsInt(850,30,[1,2],4);
 for(let p=1;p<=2;p++)a.UMSX_Properties("blend"+(3-p),"UMS.ui.850."+p,850,p,[p],false);
 assert.deepEqual(blends,[null,6,0]);
}
console.log("PASS image blend before first setter, explicit zero, remapped seats and XML exclusion x100");

assert(slots.delete('Intblend1Prop2048'));
table.delete('UMS.VerifyError');
blends[2]=4;
a.UMSX_Properties('blend1','UMS.ui.850.2',850,2,[2],false);
assert.equal(blends[2],4);
assert.match(table.get('UMS.VerifyError'),/Missing blend mode blend1 P2/);
console.log("PASS missing blend payload rejected before mutation");

table.delete('UMS.VerifyError');
blends[1]=0;
a.DialogControlSetPropertyAsInt=()=>{};
a.UMSX_Properties('blend2','UMS.ui.850.1',850,1,[1],false);
assert.match(table.get('UMS.VerifyError'),/blend2 P1 BlendMode expected 6 got 0/);
console.log("PASS ignored blend setter reported with seat and actual value");
