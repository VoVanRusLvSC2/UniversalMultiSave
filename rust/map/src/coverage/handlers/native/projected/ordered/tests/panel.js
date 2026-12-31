// Run the actual panel and control functions. The general projected codec
// supplies the owner occupancy and named records outside the ordered pass.
const c_invalidDialogControlId=0, c_invalidDialogId=0;
const c_triggerControlTypeImage=3, c_triggerControlTypeLabel=4;
const IntToString=String;
let records=new Map(), properties=new Map(), id=0;
const ids=new Map(), memory=new Map();
const view={page:[],cells:[]};
function DataTableValueExists(_,k){return memory.has(k);}
function DataTableGetInt(_,k){return memory.get(k);}
function DataTableSetInt(_,k,v){memory.set(k,v);}
function DataTableSetString(_,k,v){throw Error(k+" "+v);}
function UMS_LoadInt(k){return records.get(k)||0;}
function UMS_SaveInt(k,v){records.set(k,v);}
function UMS_LoadBool(k){return !!records.get(k);}
function libA55E0401_gf_GuiGet(k){return records.get(k);}
function DialogIsFullscreen(){return false;}
function DialogGetRelativeDialog(){return 0;}
function UMS_RegisterControl(){}
function UMS_RegisterDialog(){}
function UMSL47_ForgetControl(){}
function UMSX_DialogDestroy(p){for(let [n,v] of ids)if(v.p===p)ids.delete(n);}
function UMSF49_ResolveWindow(){return ++id;}
function UMSX_DialogControlCreate(p,t){ids.set(++id,{p,t});return id;}
function DialogControlGetDialog(n){return ids.get(n).p;}
function DialogControlGetType(n){return ids.get(n).t;}
function UMSX_StockPosition47(){}
function UMSX_Control(k,n,save){
    if(save)properties.set(k,ids.get(n).data);
    else ids.get(n).data=properties.get(k);
}
function UMSX_CheckStock47(k,n){if(ids.get(n).data!==properties.get(k))throw Error(k);}
function UMSF49_SeatRecord(k,n,p,t,check,r){return check || (r===t+2 && ids.get(n).p===p);}
function phase(n){if(!UMSF50_Ordered@panel(n))throw Error("phase "+n);}
