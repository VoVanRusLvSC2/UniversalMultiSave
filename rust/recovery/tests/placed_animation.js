const bank = new Map(), live = new Map(), calls = [];
const c_animNameDefault = "default", libA55E0401_gv_ums_src = 1, libA55E0401_gv_ums_sec = "state";
const IntToString = String, DoodadFromId = id => id, ActorFromDoodad = site => site;
const items = [{site:17}, {site:null}];
const UMS_LoadInt = k => bank.get("I"+k) ?? 0, UMS_SaveInt = (k,v) => bank.set("I"+k,v);
const UMS_LoadBool = k => !!bank.get("B"+k);
const UMSX_BankKeyExists = (b,s,k) => bank.has(k);
const DataTableValueExists = (_,k) => live.has(k), DataTableValueRemove = (_,k) => live.delete(k);
const DataTableSetInt = (_,k,v) => live.set(k,v), DataTableGetInt = (_,k) => live.get(k) ?? 0;
const DataTableSetString = (_,k,v) => { throw Error(k+": "+v); };
const ActorSend = (id,msg) => calls.push(id+" "+msg);
const libNtve_gf_PlayAnimation = (id,channel,clip) => calls.push(id+" play "+clip);
const UMS47_doodadValid = () => true;
const UMS47_doodadLoad = k => items[Number(k.split("_").pop())].site;
const UMS47_doodadMatches = (k,site) => UMS47_doodadLoad(k)===site;
function check(ok) { if (!ok) throw Error("Invalid placement replay: "+calls); }
function snapshot() {
    bank.clear();
    UMSD47_IO(true);
    check(checkField(0));
}
function restore() {
    calls.length=0;
    check(checkField(1));
    UMSD47_IO(false);
    check(checkField(2));
}
snapshot();
for(let i=0;i<100;i++) {
    UMSD47_Animation(17,1);
    UMSD47_Animation(31,2);
    restore();
    check(calls.join(",")==="17 AnimClear default,31 AnimClear default");
    restore();
    check(calls.length===0);
}
UMSD47_Animation(17,1);
snapshot();
UMSD47_Animation(17,2);
restore();
check(calls.join(",")==="17 play Open");
live.delete(UMSD47_Key(17)+"A");
check(!checkField(2));
live.clear();
restore();
check(calls.join(",")==="17 play Open");
items[1].site=55;
check(!checkField(1));
items[1].site=null;
const action="I"+UMSD47_Key(17)+"A";
bank.delete(action);
check(!checkField(1));
bank.set(action,2);
check(!checkField(1));
bank.set(action,1);
bank.delete("I"+UMSD47_Key(31)+"Anim56");
check(!checkField(1));
