let bank = {}, live = [], issue = "";
const IntToString=String;
function UMS_SaveInt(k,v){bank[k]=v}
function UMS_LoadInt(k){return bank[k]||0}
function UMS_LoadString(k){return bank[k]||""}
function UMSX_Read(i){return live[i]?.[1]||""}
function DataTableSetString(_,k,v){issue=k+" "+v}
function test(phase,handle,ok) {
    issue="";
    if (UMSF62_PointSlot(phase,"slot","marker","flare",handle)!==ok ||
        (!!issue)===ok) throw Error("phase "+phase+" "+issue);
}
function capture(pairs,id) {
    live=pairs;
    bank={XCount:pairs.length};
    test(0,id,true);
    pairs.forEach(([k,v],i)=>{bank["X"+i+"K"]=k;bank["X"+i+"V"]=v;});
    return {...bank};
}
const initial=capture([],null);
const before=capture([["weather","snow"],["marker","flare"]],11);
const after=capture([["marker","absent"],["weather","snow"]],null);
for(let n=0;n<100;n++){
    for(let snapshot of [before,after,initial]){
        bank={...snapshot};
        test(1,99,true);
        live=Array.from({length:bank.XCount},(_,i)=>[bank["X"+i+"K"],bank["X"+i+"V"]]);
        test(2,snapshot===before?n+20:null,true);
        test(2,snapshot===before?null:77,false);
    }
}
for(let patch of [{slot:0},{slot:1},{X1K:"other"},{X1V:"absent"},{X0V:"flare"},
    {X0K:"marker"},{XCount:1},{XCount:1025},{X1V:""}]){
    bank={...before,...patch};
    test(1,null,false);
}
live=[["marker","flare"]];
test(0,null,false);
bank=before;
test(2,44,false);
