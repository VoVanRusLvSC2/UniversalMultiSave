// Distinguish zero, absent and the different bank key types.
const bank=new Map(), live=new Map(), messages=[], errors=[];
const libA55E0401_gv_ums_src=0, libA55E0401_gv_ums_sec=0;
const UMSX_BankKeyExists=(_,section,k)=>bank.has(k);
for(const [kind,prefix] of Object.entries({Int:"I",Bool:"B",Real:"F",Color:"C"})){
    globalThis["UMS_Save"+kind]=(k,v)=>bank.set(prefix+k,v);
    globalThis["UMS_Load"+kind]=k=>bank.get(prefix+k)??0;
}
for(const kind of ["Color","Fixed","Int"]){
    globalThis["DataTableSet"+kind]=(_,k,v)=>live.set(k,v);
    globalThis["DataTableGet"+kind]=(_,k)=>live.get(k)??0;
}
const DataTableValueExists=(_,k)=>live.has(k), DataTableValueRemove=(_,k)=>live.delete(k);
const DataTableSetString=(_,k,v)=>errors.push([k,v]);
let missing=null;
const DoodadFromId=id=>id===missing?null:id, ActorFromDoodad=id=>id;
const ActorSend=(id,msg)=>messages.push([id,msg]);
const FixedToString=n=>n.toFixed(6), IntToString=String;
const libNtve_gf_SetPosition2DH=(x,y)=>"XY "+x+","+y;
const libNtve_gf_SetTintColor=(c,h)=>"Color "+c+" "+h;

const tokens=[];
const UMSX_Read=i=>tokens[i]??"";
const UMS_LoadString=k=>bank.get("S"+k)??"";

/* JOURNAL */

function expect(ok,what){
    if(!ok) throw Error(what+" "+JSON.stringify({messages,errors}));
}
function change(){
    UMSD47_Height(5,6);
    UMSD47_Move(5,8,9);
    UMSD47_Tint(8,"red",2);
    messages.length=0;
}
UMSD47_IO(true);
for(let n=0;n<100;n++){
    change();
    UMSD47_IO(false);
    expect(!errors.length && !live.size && messages.length===3,"default rollback");
    expect(messages[0][1]==="XY 1,2" && messages[1][1]==="SetZ -2" &&
        messages[2][1]==="SetTintColor 10,20,30 1.0","placement baseline");
    messages.length=0;
    UMSD47_IO(false);
    expect(!messages.length,"duplicate baseline reset");
}
UMSD47_Height(5,0);
UMSD47_Move(5,0,0);
UMSD47_Tint(8,"black",0);
UMSD47_IO(true);
change();
live.clear();
UMSD47_IO(false);
expect(!errors.length && messages.length===3 && messages[0][1]==="XY 0,0" &&
    messages[1][1]==="SetZ 0.000000" && messages[2][1]==="Color black 0","fresh session");
change();
missing=8;
UMSD47_IO(false);
expect(!messages.length && errors.length===1 && errors[0][0]==="UMS.VerifyError","missing late target");
missing=null;
errors.length=0;
const recordHeight=globalThis.DataTableSetFixed;
globalThis.DataTableSetFixed=(scope,key,value)=>recordHeight(scope,key,key.endsWith("Z")?value+1:value);
UMSD47_IO(false);
expect(errors.length===1 && errors[0][1].includes("height journal mismatch"),"lost height write");
globalThis.DataTableSetFixed=recordHeight;
messages.length=0;
for(const [key,value] of [...bank]){
    if(!key.startsWith("F") && !key.startsWith("C")) continue;
    errors.length=0;
    bank.delete(key);
    UMSD47_IO(false);
    expect(!messages.length && errors.length===1 && errors[0][0]==="UMS.VerifyError","truncated "+key);
    bank.set(key,value);
}

// A valid identity alone is insufficient. The slot may be null or refer
// to the constructor's own placement, with both tint components present.
const lamps=[{site:null},{site:8}];
const slot=i=>"@TINT_KEY_"+i;
const tintField=UMSF52_Tint@TINT_KEY;
const j=UMSD47_Key(8);
for(let n=0;n<100;n++){
    bank.clear();
    live.clear();
    errors.length=0;
    messages.length=0;
    const c=n%2?"red":"black", h=n%2?2:0;
    expect(!tintField(0),"non-null field without a live tint");
    UMSD47_Tint(8,c,h);
    for(let i=0;i<2;i++) UMS47_doodadSave(slot(i),lamps[i].site);
    UMSD47_IO(true);
    // The visual callback restores tokens before the field apply hook.
    const expected=n%2?"1111111111111111":"2222222222222222";
    const channel="aaaa0000aaaa0000";
    tokens.length=0;
    expect(!tintField(0),"no opacity observation");
    tokens.push("unrelated",expected);
    UMS_SaveInt("XCount",2);
    bank.set("SX0K","other");
    bank.set("SX0V","unrelated");
    bank.set("SX1K",channel);
    bank.set("SX1V",expected);
    expect(tintField(0) && tintField(1),"capture/preflight");
    tokens.push(expected);
    expect(!tintField(0),"duplicate opacity token");
    tokens.pop();
    for(const k of ["SX1K","SX1V"]){
        const prior=bank.get(k);
        bank.delete(k);
        expect(!tintField(1),"missing opacity pair "+k);
        bank.set(k,prior);
    }
    bank.set("SX0K",channel);
    expect(!tintField(1),"other message on tracked channel");
    bank.set("SX0K","other");
    for(const k of ["B"+j+"T","C"+j+"C","F"+j+"H"]){
        const prior=bank.get(k);
        bank.delete(k);
        expect(!tintField(1),"missing component "+k);
        bank.set(k,prior);
    }
    UMS47_doodadSave(slot(1),5);
    expect(!tintField(1),"unrelated but valid placement");
    UMS47_doodadSave(slot(1),8);
    missing=8;
    expect(!tintField(1),"missing placed actor");
    missing=null;
    lamps[0].site=8;
    lamps[1].site=null;
    live.clear();
    messages.length=0;
    for(let i=0;i<2;i++) lamps[i].site=UMS47_doodadLoad(slot(i),lamps[i].site);
    expect(!tintField(2),"missing restored journal");
    UMSD47_IO(false);
    tokens[1]=n%2?"2222222222222222":"1111111111111111";
    expect(!tintField(2),"stale restored opacity");
    tokens[1]=expected;
    expect(tintField(2) && !errors.length && lamps[0].site===null && lamps[1].site===8 &&
           messages.length===1 && messages[0][1]==="Color "+c+" "+h,"restored tint and empty reference");
    live.set(j+"H",h+1);
    expect(!tintField(2),"wrong HDR");
    live.set(j+"H",h);
    live.set(j+"C","other");
    expect(!tintField(2),"wrong color");
}
