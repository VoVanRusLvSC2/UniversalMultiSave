const c_invalidDialogControlId=0,c_invalidDialogId=0;
const c_triggerControlTypeButton=1,c_triggerControlTypeImage=2,c_triggerControlTypeLabel=3;
const c_triggerControlTypeProgressBar=5,c_triggerControlTypePortrait=6,c_triggerControlTypeEditBox=7;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
const bank=new Map(),table=new Map(),windows=new Set(),children=new Map();
const DataTableGetInt=(_,k)=>table.get(k)??0,DataTableSetInt=(_,k,v)=>table.set(k,v);
const DataTableGetString=(_,k)=>table.get(k)??"", DataTableSetString=DataTableSetInt;
const DataTableValueRemove=(_,k)=>table.delete(k);
const DataTableValueExists=(_,k)=>table.has(k);
const UMS_LoadInt=k=>bank.get(k)??0, UMS_SaveInt=(k,v)=>bank.set(k,v);
const UMS_LoadBool=k=>bank.get("B"+k)===1,UMSX_BankKeyExists=(_,s,k)=>bank.has(k);
const StringSub=(s,a,b)=>s.slice(a-1,b),IntToString=String,StringLength=s=>s.length;
let serial=1000, failAt=0;
const UMSF49_WindowRecord=k=>bank.has("B"+k+"Live");
const UMSF49_VerifyWindow=(k,id)=>windows.has(id);
function UMSF49_ResolveWindow(){const id=++serial; windows.add(id);return id;}
function UMSX_DialogDestroy(id){
    if(!windows.delete(id)) throw Error("double retirement");
    for(const [key,c] of children) if(c.owner===id) children.delete(key);
}
function UMSX_DialogControlCreate(owner,kind){
    if(!windows.has(owner)) throw Error("stale parent");
    if(failAt===kind) return 0;
    const id=++serial;
    children.set(id,{owner,kind,value:""});
    return id;
}
const DialogControlGetDialog=id=>children.get(id).owner;
const DialogControlGetType=id=>children.get(id).kind;
const UMSX_StockPosition47=()=>{},UMSX_CheckStock47=()=>{};
function UMSX_Control(slot,id,save){
    if(save)bank.set(slot+"value",children.get(id).value);
    else children.get(id).value=bank.get(slot+"value");
}
const UMSF49_GraphControl=(slot,id,parent,kind,before)=>bank.has(slot+"value") &&
    (before || (children.get(id).owner===parent && children.get(id).value===bank.get(slot+"value")));
function check(ok){if(!ok)throw Error(table.get("UMS.VerifyError")||table.get("UMS.Block")||"panel mismatch");}
const key="slot_1_3",recipe="ILB";
function make(optional){
    const w=UMSF49_ResolveWindow();
    UMSW75_Start(w);
    let id;
    for(let n=0;n<3;n++) {
        if(n===1&&!optional) continue;
        id=UMSX_DialogControlCreate(w,UMSF75_Type(recipe,n));
        children.get(id).value=n===1?"":"value"+n;
        UMSW75_Publish(w,id,n);
    }
    return [w,id];
}
const phase=(n,id=0,b=0)=>UMSF75_Children(key,id,b,recipe,5,n);
for(const optional of [false,true])for(const linked of [true,false]){
    let [id,b]=make(optional);
    bank.clear();
    bank.set("B"+key+"Live",1);
    check(phase(0,id,linked?b:0));
    check(Array.from(bank.values()).every(v=>typeof v!=="number"||v<1000));
    UMSX_DialogDestroy(id);
    table.clear();
    id=0;
    for(let i=0;i<100;i++){
        check(phase(1));
        const old=id;
        id=UMSF75_Replace(key,id,recipe,5);
        b=UMSF75_Button(key,id,3);
        check(table.size===children.size+1);
        check(id!==old&&windows.size===1&&children.size===(optional?3:2));
        check(phase(2,id,b)&&Boolean(b)===linked);
        if(linked) check(children.get(b).value==="value2");
        else check(!phase(2,id,serial));
        for(const c of children.values())c.value="future";
        check(!phase(2,id,b));
        table.delete("UMS.VerifyError");
    }
    failAt=c_triggerControlTypeButton;
    check(UMSF75_Replace(key,id,recipe,5)===id&&windows.has(id)&&windows.size===1);
    failAt=0;
    table.delete("UMS.VerifyError");
    bank.set(key+"copy75",0);
    check(!phase(1));
    table.delete("UMS.Block");
    bank.clear();
    bank.set("B"+key+"Live",0);
    check(phase(0)&&phase(1));
    check(UMSF75_Replace(key,id,recipe,5)===0&&phase(2));
    check(!windows.size&&!children.size&&!table.size);
}

// The same button field is assigned twice in one extension. Restoring it
// must select the later site, even when the previous child is still alive.
const StringFind=(value,needle)=>value.indexOf(needle)+1;
const kinds="IBBLIL", allowed="/0/3/15/51/";
function observe(mask) {
    const id=UMSF49_ResolveWindow();
    UMSW75_Start(id);
    for(let i=0;i<kinds.length;i++) if(mask & (1<<i)) {
        const c=UMSX_DialogControlCreate(id,UMSF75_Type(kinds,i));
        children.get(c).value="item"+i;
        UMSW75_Publish(id,c,i);
    }
    return id;
}
for(const saved of [3,15,51]){
    bank.clear();
    let id=observe(saved);
    const original=UMSF76_Button(id,6);
    check(children.get(original).value===(saved===15?"item2":"item1"));
    bank.set("B"+key+"Live",1);
    check(UMSF76_Children(key,id,kinds,3,allowed,0));
    check(UMSF76_Binding(key,id,6,original,0));
    UMSF75_Retire(id,kinds.length);
    id=observe(saved===15?51:15);
    for(let i=0;i<100;i++){
        check(UMSF76_Children(key,0,kinds,3,allowed,1));
        id=UMSF75_Replace(key,id,kinds,3);
        check(UMSF76_Children(key,id,kinds,3,allowed,2));
        const active=UMSF76_Button(id,6);
        check(active!==original&&UMSF76_Binding(key,id,6,active,2));
        check(children.get(active).value===(saved===15?"item2":"item1"));
        check(!UMSF76_Binding(key,id,6,original,2));
        table.delete("UMS.VerifyError");
        children.get(active).value="changed";
    }
    UMSF75_Retire(id,kinds.length);
    check(!windows.size&&!children.size&&!table.size);
}
bank.clear();
bank.set("B"+key+"Live",1);
const incomplete=observe(7);
check(!UMSF76_Children(key,incomplete,kinds,3,allowed,0));
UMSF75_Retire(incomplete,kinds.length);
check(table.get("UMS.Block").includes("unknown extension"));

// Branch-dependent artwork shifts the ordinal of the next row's button.
table.clear();
const UMS_LoadString=k=>bank.get(k)??"",UMS_SaveString=UMS_SaveInt,UMS_SaveBool=(k,v)=>bank.set("B"+k,+v);
const DataTableSetBool=DataTableSetInt,c_triggerControlTypeUnitModel=4;
const c_maxPlayers=2,UMS_GetMappedPlayer=p=>p,PlayerType=()=>1,PlayerStatus=()=>1;
const c_playerTypeUser=1,c_playerStatusActive=1;
function grid(shape){
    const id=UMSF49_ResolveWindow();
    UMSW77_Open(id);
    for(let n=0;n<shape.length;n++){
        const c=UMSX_DialogControlCreate(id,UMSF75_Type(shape,n));
        UMSW77_Add(id,c,shape[n]);
        children.get(c).value="row"+n;
    }
    UMSW77_Close(id);
    return id;
}
for(const [shape,map] of [["IBIB","BD"],["IBLILIB","BG"],["LMIB","D-"]]){
    bank.clear();
    let id=grid(shape);
    check(UMSF77_Grid(key,id,UMSF77_Shape(key,id,0),map,0));
    const first=UMSF77_Cell(id,map,0);
    check(UMSF77_Link(key,id,map,0,first,0));
    for(let n=0;n<100;n++){
        check(UMSF77_Grid(key,0,UMSF77_Shape(key,0,1),map,1));
        id=UMSF77_Replace(key,id);
        check(UMSF77_Grid(key,id,UMSF77_Shape(key,id,2),map,2));
        const active=UMSF77_Cell(id,map,0);
        check(active!==first&&UMSF77_Link(key,id,map,0,active,2));
        check(children.get(active).kind===c_triggerControlTypeButton);
        children.get(active).value="changed";
        check(!UMSF77_Grid(key,id,shape,map,2));
        table.delete("UMS.VerifyError");
    }
    check(!UMSF77_Grid(key,0,shape,"--",1));
    table.delete("UMS.Block");
    table.delete(UMSW75_Panel(id)+"shape");
    UMSF75_Retire(id,shape.length);
    check(!windows.size&&!children.size&&!table.size);
}
bank.set("modelSeats48",2);
check(!UMSF77_Model("model",0,1));
bank.set("modelu1Prop",65536|4194304);
check(UMSF77_Model("model",0,1));
check(!UMSF77_Model("model",7,2));
for(const prop of [65536,4194304]){
    bank.set("modelu1Prop"+prop,"value"+prop);
    table.set("UMS.ui.7.1Prop"+prop,"value"+prop);
}
check(UMSF77_Model("model",7,2));
