// Execute the actual Galaxy guards, including the mod's retirement hooks.
const local=new Map(), bank=new Map();
const DataTableValueExists=(_,k)=>local.has(k);
const DataTableGetInt=(_,k)=>local.get(k)??0;
const DataTableGetString=(_,k)=>local.get(k)??"";
const DataTableSetInt=(_,k,v)=>local.set(k,v);
const DataTableSetString=DataTableSetInt, DataTableSetBool=DataTableSetInt;
const DataTableValueRemove=(_,k)=>local.delete(k);
const UMS_SaveInt=(k,v)=>bank.set(k,v), UMS_SaveString=UMS_SaveInt;
const UMS_LoadInt=k=>bank.get(k), UMS_LoadString=UMS_LoadInt;
const IntToString=String, BoolToInt=Number;
const libA55E0401_gf_GuiGet=k=>k==="stamp"?"tick":"rev";
const libA55E0401_gf_GuiSessionKey=k=>k;
const UMSX_UnmountDialog=()=>{}, DialogDestroy=()=>{}, DialogDestroyAll=()=>{};
let owner=30, child=51, reads=0, uxDialogEpoch=0;
function check(ok){if(!ok)throw Error("Existing UI mismatch after "+reads+" reads");}
function DialogControlGetDialog(id){check(id===child);reads++;return owner;}
function DialogControlGetType(id){check(id===child);reads++;return 3;}
function DialogIsModal(id){check(id===owner);reads++;return false;}
function pair(phase){
    UMSF50_ExistingWindow("host",owner,false);
    return UMSF50_Existing("button",child,true,phase)&&UMSF50_Existing("host",owner,false,phase);
}
for (const retire of [()=>UMSX_DialogDestroy(owner),()=>UMSX_DialogDestroyAll()]) {
    check(pair(0));
    for(let i=0;i<100;i++)check(pair(1)&&pair(2));
    UMSX_DialogDestroy(owner+1);
    check(pair(1));
    retire();
    // A replacement may have the same ID and matching type. Never probe it.
    const before=reads;
    for(const phase of [1,2]){
        check(!UMSF50_Existing("button",child,true,phase));
        check(!UMSF50_Existing("host",owner,false,phase));
    }
    check(reads===before&&local.has("UMS.Block")&&local.has("UMS.VerifyError"));
    // A new game keeps the portable bank, with different physical IDs.
    local.clear();owner++;child++;
    check(pair(1)&&pair(2));
}
check(pair(0));
for(const prefix of ["UMS48.Children.","UMS47.G."]){
    const key=prefix+(prefix==="UMS47.G."?child:owner);
    local.set(key,1);
    const before=reads;
    check(!UMSF50_Existing("button",child,true,1)&&reads===before);
    check(UMSF50_Existing("host",owner,false,1));
    local.delete(key);
}
