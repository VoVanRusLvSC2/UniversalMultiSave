// Execute the actual Galaxy helpers with deterministic native boundaries.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const table=new Map(), save=new Map(), skins=['','blue',''], modes=[], scales=[], heights=[];
let now=10;
const a={
  uxSkipped:0,c_maxPlayers:3,c_uiModeConsole:2,uxMode30:[0,0,0],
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
 const text=fs.readFileSync(file,'utf8');
 for (const f of text.matchAll(/^(?:void|bool|string|fixed|int) (\w+)\(([^)]*)\) \{([\s\S]*?)^\}/gm)){
  if (names&&!names.includes(f[1]))continue;
  const code='function '+f[1]+'('+f[2].replace(/\w+ (\w+)/g,'$1')+'){'+f[3].replace(/^(\s*)(int|fixed|string|bool|playergroup) /gm,'$1let ').replaceAll('x/30','Math.trunc(x/30)')+'}';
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
const entire={},left={};
Object.assign(a,{ums_track:true,ums_width:32,ums_height:1,ums_chunks:2,ums_cell:4,
 ums_bits:[[],[15,3],[7,0]],ums_scanned:[],ums_fogFill:[0,0,0],
 RegionEntireMap:()=>entire,RegionContainsPoint:(r,p)=>r===left&&p[0]<8,
 IntToFixed:x=>x,Point:(x,y)=>[x,y],c_fillTypeFogged:0,VisFillArea(){}});
load('mod/Fog.galaxy',['ums_forgetSight']);
a.libA55E0401_gf_GuiForgetSight=a.ums_forgetSight;
a.UMSX_VisFillArea(1,left,2,false);
assert.deepEqual(a.ums_bits[1],[12,3]);
a.UMSX_VisFillArea(1,entire,2,false);
assert.deepEqual(a.ums_bits[1],[0,0]);assert.equal(a.ums_fogFill[1],3);
assert.deepEqual(a.ums_bits[2],[7,0]);
console.log("PASS whole and partial regional visibility invalidate old sampled cells only for the recipient");

const placements=[];
Object.assign(a,{
  c_playerTypeUser:1,c_playerStatusActive:1,PlayerType:()=>1,PlayerStatus:()=>1,
  DialogControlSetPosition:(id,g,...v)=>placements.push(['pos',id,...g,...v]),
  DialogControlSetPositionRelative:(id,g,...v)=>placements.push(['rel',id,...g,...v]),
  DialogControlSetSize:(id,g,...v)=>placements.push(['size',id,...g,...v]),
  DialogControlSetVisible:(id,g,...v)=>placements.push(['visible',id,...g,...v]),
});
load('mod/Tracked.galaxy',['UMSX_Key','UMSX_Position','UMSX_LayoutKey','UMSX_Layout',
  'UMSX_DialogControlSetPosition','UMSX_DialogControlSetPositionRelative',
  'UMSX_DialogControlSetSize','UMSX_DialogControlSetVisible']);
load('ums_scenario/galaxy/LibraryLayout.galaxy');
a.UMSX_Key('panel',0,72);
a.UMSX_DialogControlSetPosition(73,[1],3,0,-12);
a.UMSX_DialogControlSetVisible(73,[1],false);
a.UMSX_DialogControlSetSize(73,[1],100,30);
a.UMSX_DialogControlSetPositionRelative(73,[2],4,72,5,10,20);
a.UMSL_Grid('grid',73,true);
a.UMSX_Key('panel',72,87);
placements.length=0;
a.UMSL_Grid('grid',88,false);
assert.deepEqual(placements,[
 ['visible',88,2,false],['size',88,2,100,30],['pos',88,2,3,0,-12],['rel',88,1,4,87,5,10,20]
]);
console.log("PASS library layout remaps two players, parent keys and negative offsets");
