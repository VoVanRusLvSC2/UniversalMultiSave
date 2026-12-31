const StringToInt=Number;
const StringWord=(s,i)=>s.split(" ")[i-1];
const DialogIsFullscreen=()=>false;
const DialogGetRelativeDialog=i=>parents[i];
const DialogGetAnchor=i=>1;
const DialogGetRelativeAnchor=i=>2;
const DialogGetOffsetX=i=>x;
const DialogGetOffsetY=i=>5;
const UMS_LoadBool=k=>bank[k]==="1";
const UMSF49_WindowRecord=k=>!!bank["dialog_"+k];
const libA55E0401_gf_GuiGet=k=>bank[k];
let error="",x=4;
const DataTableSetString=(_,k,v)=>{error=k;};
const parents={};
const bank={aLive:"1",bLive:"1",BcLive:"0",dialog_a:"root",
    dialog_b:"0 1 4 4 1 4 5 0 1 2",layoutdialog_b:"0 relative a"};
for(let n=0;n<100;n++){
    let p=n+1,i=200+n;
    parents[i]=p;
    const run=phase=>UMSF67_AnchoredCell("b",i,"a",p,phase,true);
    const vacant=(phase,id)=>UMSF67_AnchoredCell("c",id,"a",p,phase,false);
    for(let phase=0;phase<=2;phase++){
        if(!run(phase)||!vacant(phase,0))throw Error("cold load");
    }
    x=9;
    if(run(2)||error!=="UMS.VerifyError")throw Error("missed offset");
    x=4;
    parents[i]=p+1;
    if(run(1)||error!=="UMS.Block")throw Error("wrong parent");
    parents[i]=p;
    if(vacant(0,123)||vacant(2,123))throw Error("stale handle");
    delete bank.BcLive;
    if(vacant(1,0))throw Error("missing empty slot");
    bank.BcLive="0";
    bank.layoutdialog_b="0 relative other";
    if(run(1))throw Error("bad key");
    bank.layoutdialog_b="0 relative a";
}
true;
