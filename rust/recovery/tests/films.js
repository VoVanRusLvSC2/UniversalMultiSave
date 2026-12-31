// Execute the actual cutscene lifecycle and reference checks. SC2 controls
// and player mapping are deterministic substitutes. IDs deliberately repeat.
const c_cutsceneNone=0,c_maxPlayers=5;
const ufId=Array(17).fill(0),ufSerial61=[],ufPath=[],ufControl=[],ufPos=[],ufFacing=[],
    ufAudience=[],ufPlaying=[],ufStart=[],ufOffset=[],ufVisible=[],ufFilter=[],ufFilterCount=[],
    ufSeen=[],ufSuppress=[],ufLastEvent=[],ufEventTime=[],ufMarker=[],ufRangeEnd=[],ufRangeDuration=[],ufEnd=[];
let ufGeneration61=0,ufFocus=0,ufOverflow=0,uwFilmSerial=0,uwFilmDialog=0;
const table=new Map();
function DataTableSetInt(_,key,n){table.set(key,n);}
function DataTableValueExists(_,key){return table.has(key);}
function DataTableGetInt(_,key){return table.get(key);}
function TriggerCreate(){return {};}
function TriggerAddEventCutsceneEndSceneFired(){}
function UMSX_TriggerDestroy(){}
function CutsceneStop(){}
function PlayerGroupCopy(group){return group.slice();}
function PlayerGroupHasPlayer(group,p){return group.includes(p);}
function UMS_GetMappedPlayer(p){return p===2?3:p;}
function UMS_GetMissionTime(){return 2.0;}
function IntToString(n){return String(n);}
function assert(b){if(!b)throw Error("film reference regression");}
let bank={};
function libA55E0401_gf_GuiGet(k){return String(bank[k]??"");}
function UMS_LoadInt(k){return bank["I"+k]??0;}
function UMS_LoadBool(k){return bank["B"+k]===1;}
function UMS_LoadString(k){return bank["S"+k]??"";}
const k="field", path="test", id=17;
const open=(slot,asset,player)=>UMS_FilmTrack(slot,id,asset,null,0,[player],true);
const save=ref=>UMS_FilmSlot(UMSF61_Current(k,ref));
const reopen=()=>UMSF61_Bind(k,UMS_FilmHandle(UMS_LoadInt(k)));
assert(UMSF61_Publish(k,path,true)===0);
open(2,path,2);
let ref=UMSF61_Publish(k,path,false);
assert(ref===id && save(ref)===2);
for(let n=0;n<100;n++){
    UMS_FilmRelease(2,true);
    assert(save(ref)===-1);
    // Same native ID, slot and asset, but a different film generation.
    open(2,path,3);
    assert(save(ref)===-1);
    bank={Ifield:-1};
    assert(UMSF61_Record(k,false,path));
    assert(reopen()===0&&UMSF61_Matches(k,0,path));
    bank={Ifield:2,IFilm21Mask:4,SFilm21_2:path,BFilm21_2absolute:1,IFilm21_2aud:4,
          IFilm21_2ms:4500,BFilm21_2show:1,BFilm21_2play:1};
    assert(UMSF61_Record(k,false,path)&&!UMSF61_Record(k,true,path));
    ref=reopen();
    assert(!UMSF61_Matches(k,ref,path));
    ufOffset[2]=4500;
    assert(UMSF61_Matches(k,ref,path)&&save(ref)===2);
    ufAudience[2]=[2];
    assert(!UMSF61_Matches(k,ref,path));
    for(const [key,value] of Object.entries({Ifield:0,IFilm21Mask:0,SFilm21_2:"another",
       BFilm21_2absolute:0,IFilm21_2ms:undefined,BFilm21_2play:2,BFilm21_2show:undefined})){
        const before=bank[key];bank[key]=value;
        assert(!UMSF61_Record(k,false,path));
        bank[key]=before;
    }
}
UMS_FilmRelease(2,false);
assert(!UMSF61_Matches(k,reopen(),path));
open(16,path,2);
ref=UMSF61_Publish(k,path,true);
assert(save(ref)===16);
UMS_FilmRelease(16,false);
open(1,"later",2);
assert(UMSF61_Publish(k,path,true)===0);
assert(!UMSF61_Record(k,false,path+"x"));

// The full Galaxy save/restore path must translate the viewer and bind the
// new native handle. The later movie must not leak into a vacant slot.
let ufGlobal="",ufHeld=false,ufWasRunning=[],opened=70,seek=-1,shown=true;
function UMS_SaveInt(name,n){bank["I"+name]=n;}
function UMS_SaveBool(name,v){bank["B"+name]=Number(v);}
function UMS_SaveString(name,v){bank["S"+name]=v;}
function UMS_SaveReal(name,v){bank["R"+name]=v;}
function UMS_LoadReal(name){return bank["R"+name]??0;}
function UMS_LoadPoint(){return null;}
function PlayerGroupEmpty(){return [];}
function PlayerGroupAdd(group,p){group.push(p);}
function DataTableSetString(_,key,value){table.set(key,value);}
function CutsceneCreateNoPosition(){return ++opened;}
function CutsceneSetTime(current,ms){assert(current===opened);seek=ms;}
function CutsceneShow(current,v){assert(current===opened);shown=v;}
function FixedToInt(n){return Math.trunc(n);}
function IntToFixed(n){return n;}
UMS_FilmRelease(1,true);
open(2,path,2);
ref=UMSF61_Publish(k,path,false);
ufOffset[2]=4600;
ufVisible[2]=false;
bank={};
UMS_FilmSave();
UMS_SaveInt(k,save(ref));
const prior={...bank};
UMS_FilmRelease(2,true);
open(3,"other",1);
assert(UMSF61_Record(k,false,path));
UMS_FilmRestore();
ref=reopen();
assert(ref===opened && seek===4600 && !shown && ufId[3]===0);
assert(UMSF61_Matches(k,ref,path));
UMS_FilmRelease(2,true);
bank={};
UMS_FilmSave();
UMS_SaveInt(k,save(ref));
const empty={...bank};
for(let i=0;i<100;i++){
    bank=prior;
    UMS_FilmRestore();
    ref=reopen();
    assert(ref===opened && seek===4600 && UMSF61_Matches(k,ref,path));
    bank=empty;
    UMS_FilmRestore();
    assert(save(ref)===-1 && reopen()===0 && ufId.every(h=>h===0));
}
