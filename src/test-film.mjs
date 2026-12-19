// Exercise the generated film handlers without starting a game client.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
const source=fs.readFileSync('scenario_bind.py','utf8').split('CINEMA=r"""')[1].split('"""')[0];
const code=source.replace(/^(int|void|bool) (\w+)\(([^)]*)\) \{/gm,(_,t,n,args)=>
 'function '+n+'('+args.replace(/\w+ (\w+)/g,'$1')+') {')
 .replace(/^(\s*)(int|fixed|string|point|bool|playergroup) /gm,'$1var ');
let now=0,id=0,seek,playing;
const bank={};
const api={c_cutsceneNone:0,c_maxPlayers:16,UMS_GetMissionTime:()=>now,
    FixedToInt:Math.trunc,IntToFixed:Number,IntToString:String,
    PlayerGroupEmpty:()=>new Set(),PlayerGroupHasPlayer:(g,p)=>g.has(p),
    PlayerGroupAdd:(g,p)=>g.add(p),UMS_GetMappedPlayer:p=>p===4?8:p,
    CutsceneCreateNew:()=>++id,CutsceneCreateNoPosition:()=>++id,
    TriggerAddEventCutsceneEndSceneFired(){},TriggerCreate(){},EventCutsceneId:()=>id,
    CutscenePause(){playing=false},CutscenePlay(){playing=true},
    CutsceneSetTime:(i,x)=>seek=x,CutsceneStop(){},CutsceneLastCreated:()=>id};
for(const t of ['Int','Bool','Real','String','Point']){
    api['UMS_Save'+t]=(k,v)=>bank[k]=v;
    api['UMS_Load'+t]=k=>bank[k];
}
vm.runInNewContext(code,api);
api.UMS_FilmCreateNoPosition('Intro',new Set([1,4]),true);
now=5.5;
api.UMS_FilmPause(id);
now=15;
api.UMS_FilmSave();
api.UMS_FilmStop(id);
api.UMS_FilmRestore();
assert.equal(seek,5500);
assert.equal(playing,false);
assert.deepEqual([...api.umsFilmViewers],[1,8]);
api.UMS_FilmSetTime(id,700);
api.UMS_FilmPlay(id);
now=16.25;
api.UMS_FilmSave();
for(let i=0;i<5;i++){
    now+=25;
    api.UMS_FilmRestore();
    assert.equal(seek,1950);
    assert.equal(playing,true);
    assert.equal(id,2);
}
api.UMS_FilmEnd(false,true);
api.UMS_FilmSave();
assert.equal(bank.FilmPath,'');
console.log('PASS film pause, seek, audience remap, recreation, five repeated loads and completion');
