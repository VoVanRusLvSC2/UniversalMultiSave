const pages=[],cancel=[],accept=[],c_triggerControlTypeButton=7;
function DataTableGetBool(_,k){return !!memory.get(k);}
function build(players,save){
    ids.clear();memory.clear();
    for(let i=0;i<17;i++){
        const live=players.includes(i),key="@panel_"+i;
        pages[i]=live?++id:0;
        cancel[i]=live?UMSX_DialogControlCreate(pages[i],7):0;
        accept[i]=live?UMSX_DialogControlCreate(pages[i],7):0;
        if(!save)continue;
        records.set(key+"Live",live);
        if(live)records.set("layoutdialog_"+key,"0 absolute");
        for(let child of ["@first_","@second_"])records.set(child+i+"Raw48",live?9:1);
    }
}
build([2,5,11],true);
phase(0);
build([1,5,7],false);
for(let n=0;n<100;n++){
    if(n===50)build([],false);
    phase(1);phase(2);phase(3);
    if(ids.size!==6)throw Error("leaked button");
    for(let i=0;i<17;i++){
        if([2,5,11].includes(i)){
            if(!pages[i] || cancel[i]+1!==accept[i] || ids.get(accept[i]).p!==pages[i])throw Error("event target");
        }else if(pages[i]||cancel[i]||accept[i])throw Error("stale member");
    }
}
const before=id;
records.set("@first_5Raw48",1);
let rejected=false;
try{phase(1);}catch(e){rejected=String(e).includes("Wrong saved dialog member");}
if(!rejected||id!==before||ids.size!==6)throw Error("mutation during preflight");
records.set("@first_5Raw48",9);
const c_maxPlayers=16;
function DataTableSetBool(_,k,v){memory.set(k,v);}
let visible=false;
function DialogIsVisible(p,i){
    if(i>=c_maxPlayers)throw Error("bad seat");
    return visible && p===pages[5] && i===15;
}
function republish(slot){
    @marker
}
republish(5);
phase(1);
visible=true;
republish(5);
!UMSF50_Ordered@panel(0) && !UMSF50_Ordered@panel(1) && id===before;
