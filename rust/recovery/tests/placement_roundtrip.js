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
