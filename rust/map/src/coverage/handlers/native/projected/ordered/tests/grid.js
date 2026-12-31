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
function init(active){
    memory.clear();ids.clear();
    for(let i=0;i<4;i++){
        const key="@panel_"+i;
        const live=active && i!==0;
        view.cells[i]=[{}, {caption:0}, {caption:0}];
        view.page[i]=live?++id:0;
        if(!active)continue;
        records.set(key+"Live",live);
        if(live)records.set("layoutdialog_"+key,"0 absolute");
        for(let j=1;j<=2;j++){
            const row=i+"_"+j;
            records.set("@caption_"+row+"Raw48",live?6:1);
            if(!live)continue;
            const pic=UMSX_DialogControlCreate(view.page[i],3);
            ids.get(pic).data=row;
            memory.set("UMS.ordered."+key+"m0_"+j,pic);
            view.cells[i][j].caption=UMSX_DialogControlCreate(view.page[i],4);
        }
    }
}
init(true);
phase(0);
init(false);
for(let pass=0;pass<100;pass++){
    phase(1);phase(2);phase(3);
    if(ids.size!==12||view.page[0]!==0)throw Error("duplicate or occupied sentinel");
    for(let i=1;i<=3;i++)for(let j=1;j<=2;j++){
        const pic=memory.get("UMS.ordered.@panel_"+i+"m0_"+j);
        if(pic+1!==view.cells[i][j].caption||ids.get(pic).data!==i+"_"+j)throw Error("misordered or aliased");
        ids.get(pic).data="changed";
    }
}
records.delete("@panel_2m0_1Raw48");
let failed=false;
try{phase(1);}catch(e){failed=String(e).includes("Wrong saved dialog member");}
if(!failed)throw Error("accepted missing image");
init(true);
for(let i=0;i<4;i++){
    records.set("@panel_"+i+"Live",false);
    for(let j=1;j<=2;j++){
        records.set("@caption_"+i+"_"+j+"Raw48",1);
        records.set("@panel_"+i+"m0_"+j+"Raw48",1);
    }
}
phase(1);phase(2);phase(3);
ids.size===0 && view.page.every(p=>p===0);
