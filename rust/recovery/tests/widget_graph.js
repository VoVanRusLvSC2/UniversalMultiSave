let umsjCount=0,umsjCheck=0,umsjFault=false;
const c_invalidDialogControlId=-1,c_invalidDialogId=-1,c_maxPlayers=3;
const c_triggerControlTypeListBox=4,c_triggerControlTypePulldown=5,c_playerTypeUser=1,c_playerStatusActive=1;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
const table=new Map(),bank=new Map(),items=new Map(),windows=new Set(),aliases=new Map();
const DataTableValueExists=(_,k)=>table.has(k), DataTableValueRemove=(_,k)=>table.delete(k);
const DataTableSetInt=(_,k,v)=>table.set(k,v),DataTableSetString=DataTableSetInt;
const DataTableGetInt=(_,k)=>table.get(k)??0,DataTableGetString=(_,k)=>table.get(k)??"";
const UMS_SaveInt=(k,v)=>bank.set(k,v),UMS_SaveString=UMS_SaveInt,UMS_SaveBool=UMS_SaveInt;
const UMS_LoadInt=k=>bank.get(k)??0,UMS_LoadBool=UMS_LoadInt,UMS_LoadString=k=>bank.get(k)??"";
const IntToString=String,StringToInt=Number;
const UMS_GetMappedPlayer=p=>3-p,PlayerType=()=>1,PlayerStatus=()=>1;
let nextWindow=100,nextItem=100,removed=0;
function windowId(){const id=++nextWindow;windows.add(id);return id;}
function make(parent,kind,path=""){
    let id=++nextItem;
    items.set(id,{parent,kind,values:["","",""]});
    if(path)table.set("UMS.xml."+id,path);
    return id;
}
const UMSX_DialogControlHookupStandard=(kind,path)=>make(0,kind,path);
const UMSX_DialogControlHookup=(parent,kind,path)=>make(parent,kind,path);
function UMSX_DialogControlCreate(parent,kind){check(windows.has(parent),"bad parent");return make(parent,kind);}
const DialogControlGetType=id=>items.get(id).kind,DialogControlGetDialog=id=>items.get(id).parent;
function DialogControlDestroy(id){items.delete(id);}
function UMSX_DialogDestroy(id){
    check(windows.delete(id),"unowned window");
    removed++;
    for(const [k,v] of items)if(v.parent===id)items.delete(k);
}
function UMSX_DialogDestroyAll(){for(const id of windows)UMSX_DialogDestroy(id);}
const UMS_RegisterDialog=(key,id)=>aliases.set(key,id);
const UMSX_Key=(k,old,id)=>aliases.set(k,id);
const UMSX_StandardControl=id=>!table.has("UMS.xml."+id);
const UMSF49_WindowRecord=k=>bank.get(k+"Live");
const UMSF49_VerifyWindow=(k,id)=>aliases.get(k)===id&&windows.has(id);
function UMSF49_ResolveWindow(k){let id=windowId();UMS_RegisterDialog(k,id);return id;}
const UMSX_StockPosition47=()=>{},UMSL47_ForgetControl=()=>{},UMSX_CheckStock47=()=>{};
const UMSJ_Recipe=(m,t,p)=>(m===2&&(t===1||t===2)&&p==="")||(m===3&&t===7&&p==="Panel")||(m===4&&t===1&&p==="Choice");
const UMSX_ControlPayload=k=>bank.has(k+"value"),UMSX_FadePayload=()=>true;
const UMSX_BankKeyExists=(b,s,k)=>bank.has(k.slice(1));
const UMSF49_CheckJournal=()=>"",UMSF49_FadeMatches=()=>true;
function UMSX_Control(k,id,save){
    const c=items.get(id);
    for(let p=1;p<=2;p++){
        const s=k+"u"+p;
        if(save){
            bank.set(k+"Seats48",7);
            bank.set(s+"Type",c.kind+1);
            bank.set(s+"value",c.values[p]);
            bank.set(s+"Flags",0);
        } else c.values[UMS_GetMappedPlayer(p)]=bank.get(s+"value");
    }
}
function check(v,msg){if(!v)throw Error(msg+" "+(table.get("UMS.Block")||table.get("UMS.VerifyError")||""));}
const root=UMSJ_Window(windowId());
const first=UMSJ_Child(make(root,1));
check(first===root && UMSJ_Index(first,true)!==UMSJ_Index(root,false),"two namespaces");
const anonymous=UMSJ_Child(make(root,2));
const parked=UMSJ_Park(anonymous,true);
const second=UMSJ_Window(windowId());
const last=UMSJ_Child(make(second,1));
const panel=UMSJ_Standard(7,"Panel");
const nested=UMSJ_Attach(panel,1,"Choice");
items.get(anonymous).values=["","red","blue"];
check(UMSJ_SaveRef("owner",root,false)&&UMSJ_SaveRef("a",first,true)&&UMSJ_SaveRef("b",first,true),"aliases");
check(UMSJ_SaveRef("hole",-1,true)&&UMSJ_SaveRef("late",last,true)&&UMSJ_SaveRef("nested",nested,true),"holes");
check(UMSJ_Capture()&&UMSJ_Check(),"capture");
check(UMSJ_CheckRef("a",true)&&UMSJ_CheckRef("hole",true),"saved type");
check(!UMSJ_CheckRef("owner",true)&&!UMSJ_CheckRef("absent",false),"type confusion or missing slot");
table.delete("UMS.Block");
const snapshot=new Map(bank);
function corrupt(k,v){
    if(v===undefined)bank.delete(k);else bank.set(k,v);
    check(!UMSJ_Rebuild(false,true)&&removed===0,"preflight "+k);
    bank.clear(); for(const [x,y] of snapshot)bank.set(x,y);
    table.delete("UMS.Block");table.delete("UMS.VerifyError");
}
corrupt("UJ2_O",3);
corrupt("UJ3_u1Flags");
corrupt("UJ2_u2value");
corrupt("UJ2_u1rel","UJ123_");
corrupt("UJ6_X","Foreign");
corrupt("UJ7_O",2);
corrupt("UJCount",9000);
UMSJ_Window(windowId());
check(UMSJ_Rebuild(false,true)&&removed===3,"rollback");
UMSJ_Apply();
let a=UMSJ_Resolve("a"),b=UMSJ_Resolve("b"),art=UMSJ_Resume(parked,true);
check(a===b&&a!==first&&UMSJ_Resolve("hole")===-1&&UMSJ_VerifyRef("b",b,true),"identity");
check(art===a+1&&items.get(art).parent===UMSJ_Resolve("owner")&&items.get(art).values.join()===",blue,red","order and player mapping");
check(items.get(UMSJ_Resolve("nested")).parent===UMSJ_Id(6),"nested hookup");
check(UMSJ_Verify(),"readback");
check(UMSJ_Capture()&&UMSJ_Check(),"save again");
UMSJ_Drop(a);
check(UMSJ_Live(a,true)===0,"retired child");
nextItem=a-1;
check(UMSJ_Child(make(UMSJ_Id(1),2))===a && UMSJ_Index(a,true)>7,"recycled handle");
UMSJ_Clear();
check(UMSJ_Live(UMSJ_Id(1),false)===0&&UMSJ_SaveRef("dead",a,true),"retirement");
check(UMSJ_SaveRef("deadAlias",a,true)&&UMSJ_SaveRef("retiredWindow",UMSJ_Id(1),false),"retired alias");
check(UMSJ_Capture()&&UMSJ_Check()&&UMSJ_Rebuild(false,true)&&windows.size===0,"dead windows remain absent");
let retired=UMSJ_Resolve("dead");
check(retired< -1 && retired===UMSJ_Resolve("deadAlias") && UMSJ_VerifyRef("dead",retired,true),"retired identity");
check(UMSJ_Resolve("retiredWindow")!==retired && UMSJ_Live(retired,true)===0,"retired domains");
check(UMSJ_SaveRef("dead",retired,true)&&UMSJ_CheckRef("dead",true)&&!UMSJ_CheckRef("dead",false),"retired round trip");
