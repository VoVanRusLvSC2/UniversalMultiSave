// No audio assets or native sound device are needed in this simulation.
const uxSoundCapacity=512, c_maxPlayers=3, c_soundOffsetEnd=1;
let uxSoundLimit57=128, uxSoundExcess57=0, uxNewSound=0, uxSkipped=0;
let uxSoundWatch=null, uxHeld=true, uxSceneFrozen=true, clock=100, last=0;
const uxSound=[], uxSoundPaused=[], uxSoundFromEnd=[], uxSoundLink=[], uxSoundHost=[],
    uxSoundPoint=[], uxSoundHeight=[], uxSpeaker=[], uxListeners=[], uxSoundVolume=[],
    uxSoundStart=[], uxReplayedSound=[], uxCaptionPending=[], uxCaptionEnd=[], uxTransmission=[];
const bank=new Map(), errors=[], stopped=[], IntToString=String;
const UMS_LoadInt=k=>bank.get("I"+k)??0, UMS_SaveInt=(k,v)=>bank.set("I"+k,v);
const UMS_LoadBool=k=>bank.get("B"+k)===1, UMS_SaveBool=(k,v)=>bank.set("B"+k,v?1:0);
const UMS_LoadReal=k=>bank.get("F"+k)??0, UMS_SaveReal=(k,v)=>bank.set("F"+k,v);
const UMS_LoadString=k=>bank.get("S"+k)??"", UMS_LoadUnit=()=>null;
const UMS_SaveSoundLink=(k,v)=>{bank.set("S"+k,v.id);UMS_SaveInt(k,v.asset);};
const UMS_LoadSoundLink=k=>({id:UMS_LoadString(k),asset:UMS_LoadInt(k)});
const SoundLinkId=v=>v.id, SoundLinkAsset=v=>v.asset;
const DataTableSetString=(_,k,v)=>errors.push([k,v]), libA55E0401_gf_GuiGet=k=>String(bank.get(k)??"");
const PlayerGroupCopy=g=>new Set(g), PlayerGroupEmpty=()=>new Set();
const PlayerGroupHasPlayer=(g,p)=>g.has(p), PlayerGroupAdd=(g,p)=>g.add(p);
const UMS_GetMappedPlayer=p=>3-p, UMSX_SceneNow=()=>clock;
const TriggerCreate=()=>1, TriggerExecute=()=>{}, SoundPlayForPlayer=()=>{last++;}, SoundLastPlayed=()=>last;
const SoundPause=()=>{}, SoundSetVolume=()=>{}, SoundStop=v=>stopped.push(v);
let wait=()=>{};
const SoundWait=()=>wait();
function check(ok){if(!ok) throw Error("voice mismatch "+JSON.stringify(errors));}
function play(){
    UMSX_SoundPlayForPlayer({id:"test",asset:-1},1,new Set([1]),45,3);
    return last;
}
function save(value){
    bank.clear();
    UMS_SaveInt("Audio25",1);
    UMSX_SceneIO(true);
    UMSF57_SaveVoice("x",value);
}
// Reuse the lowest slot last. Scene replay walks slots in ascending order,
// making the engine's last playback deliberately different from the map's.
let umsv73Bound=false, umsv73Engine=null, umsv73Saved=null;
const gone=play(), other=play();
UMSX_SoundStop(gone,false);
const newest=play();
check(uxSound[0]===newest && uxSound[1]===other && UMSF73_Last()===newest);
save(newest);
UMSF57_SaveVoice("LastVoice73",UMSF73_Last());
for(let j=0;j<100;j++){
    UMSX_SceneIO(false);
    const expected=UMSX_ReplayedSound(1), distractor=UMSX_ReplayedSound(2);
    check(SoundLastPlayed()===distractor && expected!==distractor);
    check(UMSF73_RestoreCursor() && UMSF73_Last()===expected);
    UMSF57_SaveVoice("again",UMSF73_Last());
    check(UMS_LoadInt("again")===1);
    UMSX_SoundStop(UMSF73_Last(),false);
    check(uxSound[0]===null && uxSound[1]===distractor);
    const next=play();
    check(UMSF73_Last()===next);
}
UMSX_SceneIO(false);
const first=uxReplayedSound[0];
uxReplayedSound[0]=null;
check(!UMSF73_RestoreCursor() && errors.pop()[0]==="UMS.VerifyError");
uxReplayedSound[0]=first;
UMSX_SoundStop(uxSound[0],false);
UMSX_SoundStop(uxSound[1],false);
const retired=play();
UMSX_SoundStop(retired,false);
save(retired);
UMSF57_SaveVoice("LastVoice73",UMSF73_Last());
UMSX_SceneIO(false);
check(UMSF73_RestoreCursor() && UMSF73_Last()===null);
check(errors.length===0);
const expired=play();
UMSX_SoundDone(true,true);
save(expired);
check(UMSF57_VoiceRecord("x") && UMS_LoadInt("xVoice57")===2);
save(null);
check(UMSF57_VoiceRecord("x") && UMS_LoadInt("xVoice57")===1);
const old=play(), active=play();
UMSX_SoundStop(old,false);
UMSX_SoundSetVolume(active,27);
UMSX_SoundPause(active,true);
save(active);
check(UMS_LoadInt("x")===2 && UMSF57_VoiceRecord("x"));
for(let n=0;n<100;n++){
    clock+=2;
    UMSX_SceneIO(false);
    const v=UMSX_ReplayedSound(2);
    check(v!=null && v!==active && UMSF57_VoiceRestored("x",v));
    check(uxSound[0]===v && uxSoundPaused[0] && uxSoundVolume[0]===27 && uxListeners[0].has(2));
    check(!UMSF57_VoiceRestored("x",null));
    UMSX_SoundPause(v,false);
    UMSX_SoundSetVolume(v,91);
    check(!UMSF57_VoiceRestored("x",v));
}
bank.delete("IxVoice57");
check(!UMSF57_VoiceRecord("x"));
check(errors.length===0);
let bound;
for(let i=1;i<512;i++) bound=play();
save(bound);
check(uxSoundLimit57===512 && UMS_LoadInt("x")===512 && UMSF57_VoiceRecord("x"));
const excess=play();
check(uxNewSound===-1);
wait=()=>{UMSF57_SaveVoice("missing",excess);check(errors.length===1 && !bank.has("Imissing"));};
UMSX_SoundDone(true,true);
check(uxSoundExcess57===0);
