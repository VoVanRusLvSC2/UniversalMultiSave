// Production group lifecycle and record gates, with SC2 natives and the
// existing per-seat codec substituted at their API boundaries.
const c_invalidDialogControlId=-1, c_invalidDialogId=-1, c_triggerControlTypeButton=2;
let panel=-1, rows=Array(5).fill(-1), controls=new Map(), latest=0, seq=0, fail=0;
let bank={}, error="";
function assert(cond){if(!cond) throw new Error("roster simulation failed "+error);}
function makeDialog(){ return fail===-1 ? -1 : ++seq; }
function makeButton(i){
    if(fail===i) return;
    latest=++seq;
    controls.set(latest,{parent:panel, flags:[true,false,true],text:""});
}
function observe(id,i){controls.get(id).text="player"+i;}
function DialogControlLastCreated(){return latest;}
function DialogControlGetDialog(id){return controls.get(id)?.parent??-1;}
function DialogControlGetType(id){return controls.has(id)?2:-1;}
function DataTableValueExists(){return false;}
function DataTableSetString(_,k,msg){error=k+" "+msg;}
function UMSL47_ForgetControl(id){assert(controls.has(id));}
function UMSX_DialogDestroy(panel){for(let [id,c] of controls) if(c.parent===panel) controls.delete(id);}
function UMS_LoadBool(key){return bank[key];}
function UMS_SaveInt(key,v){bank["I"+key]=v;}
function UMS_LoadInt(key){return bank["I"+key]??0;}
function IntToString(n){return String(n);}
function libA55E0401_gf_GuiGet(k){return String(bank[k]??"");}
function UMSX_StockPosition47(id){assert(controls.has(id));}
function UMSX_Control(key,id,save){
    let c=controls.get(id);
    if(save){bank[key]=JSON.stringify([c.flags,c.text]);UMS_SaveInt(key+"Seats48",15);}
    else [c.flags,c.text]=JSON.parse(bank[key]);
}
function UMSF49_SeatRecord(key,id,owner,kind,before){
    if(!bank[key] || UMS_LoadInt(key+"Seats48")!==15) return false;
    let c=controls.get(id);
    return before || (c.parent===owner && bank[key]===JSON.stringify([c.flags,c.text]));
}
function UMSX_CheckStock47(_,id){assert(controls.has(id));}
function UMSF49_FixedSurface(_,id,before){return before&&id===0;}
function UMSF49_VerifyWindow(_,id){return !bank.wLive||id>0;}
function UMSF49_FixedCell(_,id,want){return (id>0)===want;}
function check(phase){return rows.every((id,i)=>UMSF60_Cell("r"+i,id,"w",panel,i>=1&&i<=3,phase));}
function save(){bank={wLive:panel>0,BwLive:panel>0?1:0};assert(check(0));return {...bank};}
function load(b){
    bank=b;
    if(!UMSF60_Window("w",panel,true)||!check(1)||!UMSF60_EnsureCase("w"))return false;
    rows.forEach((id,i)=>{if(id>0) UMSX_Control("r"+i,id,false);});
    return UMSF60_Window("w",panel,false)&&check(2);
}
const empty=save();
bank={wLive:true};assert(UMSF60_EnsureCase("w"));
const live=save();
function click(id,p){
    if(id<=0||!rows.includes(id)) return false;
    let c=controls.get(id);
    if(!c.flags[p])return false;
    c.flags[p]=false;
    c.text="";
    return true;
}
let old=rows[1];
assert(click(old,0));
const spent=save();
for(let n=0;n<100;n++){
    assert(load(empty)&&controls.size===0&&rows.every(id=>id===-1));
    assert(load(live)&&controls.size===3&&!click(old,0));
    old=rows[1];
    assert(load(live)&&old===rows[1]&&!click(old,1)&&click(old,0));
    assert(load(spent)&&!click(old,0)&&controls.get(old).text==="");
    assert(load(live)&&click(old,0));
}
assert(!load({...live,BwLive:undefined})&&rows[1]===old);
assert(!load({...empty,BwLive:1})&&rows[1]===old);
assert(!load({...live,Ir2Roster60:1})&&panel>0&&rows[1]===old);
assert(!load({...live,Ir0Seats48:15}));
controls.delete(rows[2]);
assert(load(live)&&controls.size===3&&!click(old,0));
for(fail of [-1,1,2,3]){
    assert(load(empty));
    assert(!load(live)&&panel===-1&&controls.size===0&&rows.every(id=>id===-1));
}
fail=0;
assert(load(live)&&controls.size===3&&click(rows[3],2));
