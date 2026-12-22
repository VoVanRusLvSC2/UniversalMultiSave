// Run the actual expanded adapter against a small player and dialog simulator.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import vm from 'node:vm';
const source=execFileSync('python',['-B','-c','import scenario_bind as b;print(b.film_source(True))'],{encoding:'utf8'});
const code=source.replace(/^(int|fixed|string|point|bool|playergroup|trigger)\[(\d+)\] (\w+);/gm,
    (_,t,n,k)=>'var '+k+'=Array('+n+').fill('+({string:'""',trigger:'null',bool:'false'}[t]??0)+');')
 .replace(/^(int|void|bool) (\w+)\(([^)]*)\) \{/gm,(_,t,n,args)=>
    'function '+n+'('+args.replace(/\w+ (\w+)/g,'$1')+') {')
 .replace(/^(\s*)trigger (\w+);/gm,'$1var $2=null;')
 .replace(/^(\s*)(int|fixed|string|point|bool|playergroup) (\w+);/gm,'$1var $3=0;')
 .replace(/^(\s*)(int|fixed|string|point|bool|playergroup|trigger) /gm,'$1var ');
let now=0,id=0,dialog=0,event,listener,callback,globalFilter='',loading=false;
const bank={},movies={},open=new Set(),watchers=[];
const create=()=>{movies[++id]={playing:false,shown:true};return id};
const api={c_cutsceneNone:0,c_maxPlayers:16,UMS_GetMissionTime:()=>now,UMS_IsLoading:()=>loading,
    StringFind:(s,v)=>s.indexOf(v)+1,FixedToInt:Math.trunc,IntToFixed:Number,IntToString:String,DataTableSetString(){},
    PlayerGroupEmpty:()=>new Set(),PlayerGroupHasPlayer:(g,p)=>g.has(p),PlayerGroupCopy:g=>new Set(g),
    PlayerGroupAdd:(g,p)=>g.add(p),PlayerGroupAll:()=>new Set([1,4]),UMS_GetMappedPlayer:p=>p===4?8:p,
    CutsceneCreateNew:create,CutsceneCreateNoPosition:create,CutsceneGetTriggerControl:create,
    TriggerAddEventCutsceneEndSceneFired(){},TriggerCreate:n=>({n}),TriggerDestroy(){},
    EventCutsceneId:()=>event,TriggerGetCurrent:()=>listener,TriggerExecute:(t,a,b)=>watchers.push(b),
    TriggerSkippableBegin(){},TriggerSkippableEnd(){},WaitForCutsceneToEnd:()=>callback?.(),
    CutscenePause:i=>movies[i].playing=false,CutscenePlay:i=>movies[i].playing=true,
    CutsceneSetTime:(i,x)=>movies[i].seek=x,CutsceneStop:i=>movies[i].stopped=true,
    CutsceneLastCreated:()=>id,CutsceneShow:(i,v)=>movies[i].shown=v,
    CutsceneSetFilter:(i,v)=>movies[i].filter=v,CutsceneSetGlobalFilter:v=>globalFilter=v,
    CutsceneGoToBookmark:(i,v)=>movies[i].bookmark=v,
    c_anchorCenter:0,c_triggerControlTypeCutscene:1,c_triggerRenderTypeHDR:2,
    DialogCreate:()=>++dialog,DialogDestroy:i=>open.delete(i),DialogSetVisible:i=>open.add(i),
    DialogSetFullscreen(){},DialogSetImageVisible(){},DialogControlCreate(){},
    DialogControlSetFullDialog(){},libNtve_gf_SetDialogItemCutscene(){},libNtve_gf_SetDialogItemRenderType(){}};
for(const t of ['Int','Bool','Real','String','Point']){
    api['UMS_Save'+t]=(k,v)=>bank[k]=v;
    api['UMS_Load'+t]=k=>bank[k]??(t==="String"?"":null);
}
vm.runInNewContext(code,api);
const first=api.UMS_FilmCreateNoPosition('Intro',new Set([1,4]),true);
now=5.5;
api.UMS_FilmPause(first);
api.UMS_FilmSetFilter(first,'Hero');
api.UMS_FilmShow(first,false);
const second=api.UMS_FilmCreateNew('Bridge',{x:40},62,new Set([3]),true);
api.UMS_FilmGoToBookmark(second,'Break');
api.UMS_FilmSetGlobalFilter('Mission');
now=15;
api.UMS_FilmCampaign('Movie');
assert.deepEqual(watchers,[true]);
now=16.25;
assert(api.UMS_FilmEvent(3,first,"Intro_1",1));
api.UMS_FilmSetFilter(first,'Second');
api.UMS_FilmHold(false,true);
assert.equal(movies[api.ufId[16]].playing,false);
const frozen=api.UMS_FilmTime(16);
now+=30;
assert.equal(api.UMS_FilmTime(16),frozen);
api.UMS_FilmReleaseHold(false,true);
assert.equal(api.UMS_FilmTime(16),frozen);
assert.equal(movies[api.ufId[16]].playing,true);
assert.equal(movies[first].playing,false);
console.log('PASS 30s hold preserves the movie cursor and the authored pause');
api.UMS_FilmSave();
api.UMS_FilmSetGlobalFilter('Different');
listener=api.ufEnd[1];
for(let i=0;i<5;i++){
    now+=25;
    api.UMS_FilmRestore();
    assert.equal(open.size,0);
    const [a,b,c]=[1,2,16].map(k=>movies[api.UMS_FilmHandle(k)]);
    assert.equal(globalFilter,'Mission');
    assert.equal(a.seek,5500);
    assert.equal(a.shown,false);
    assert.equal(a.filter,'Second');
    assert.equal(api.ufFilters[16],'Hero');
    assert.equal(api.ufFilterCount[1],2);
    assert(!api.UMS_FilmEvent(3,api.ufId[1],"Intro_1",1));
    assert(api.UMS_FilmEvent(3,api.ufId[1],"Intro_2",1));
    assert.equal(b.bookmark,'Break');
    assert.equal(api.ufFacing[2],62);
    assert.deepEqual([...api.ufAudience[1]],[1,8]);
    assert.deepEqual([...api.ufAudience[2]],[3]);
    assert.equal(c.seek,1250);
    assert.equal(c.playing,false);
    now+=4;
    api.UMS_FilmResume(false,true);
    assert.equal(open.size,1);
    assert.equal(watchers.at(-1),false);
    assert(!a.playing && b.playing && c.playing);
    assert.equal(api.UMS_FilmTime(16),1250);
    event=api.ufId[1];
    api.UMS_FilmEnd(false,true);
    assert.equal(api.ufId[1],event);
}
callback=()=>{api.UMS_FilmRestore();api.UMS_FilmResume(false,true)};
api.UMS_FilmWatch(false,true);
assert.equal(open.size,1);
loading=true;
api.UMS_FilmSkip(false,true);
assert.equal(open.size,1);
loading=false;
api.UMS_FilmSkip(false,true);
assert.equal(open.size,0);
event=api.ufId[1]; listener=api.ufEnd[1];
api.UMS_FilmEnd(false,true);
api.UMS_FilmStop(api.ufId[2]);
api.UMS_FilmSave();
assert.equal(bank.Film21Mask,0);
console.log('PASS parallel scenes, paused seek, viewers, filters, bookmark, five overlay restores, stale callbacks and skip');

const ranges=[];
api.CutscenePlayCutsceneRangeOverTime=(id,a,b,t)=>ranges.push([a,b,t]);
const clip=api.UMS_FilmCreateNoPosition('range',api.PlayerGroupAll(),true);
api.UMS_FilmPlayCutsceneRangeOverTime(clip,'Arrival','Launch',11);
now+=4;
api.UMS_FilmPause(clip);
api.UMS_FilmSave();api.UMS_FilmRestore();api.UMS_FilmResume(false,true);
assert.deepEqual(ranges,[['Arrival','Launch',11],['Arrival','Launch',7]]);
assert.equal(movies[api.ufId[1]].playing,false);
console.log('PASS timed bookmark range restored once and paused');

const values=new Map([['UMS.id.45','Intro'],['UMS.key.Intro',63]]);
api.DataTableValueExists=(_,k)=>values.has(k);
api.DataTableGetInt=api.DataTableGetString=(_,k)=>values.get(k);
api.UMS_FilmDialog(45,"Intro.SC2Cutscene",api.PlayerGroupAll());
now+=2;
api.UMS_FilmSave();
api.UMS_FilmRestore();
assert.equal(api.ufControl[2],63);
assert.equal(movies[api.ufId[2]].seek,2000);
console.log("PASS dialog movie rebound by key after control recreation");
