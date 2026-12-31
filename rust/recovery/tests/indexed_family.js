const panel = {win: 1, grid:[10,11,12], tip:[13,14]};
const data = {}, bindings = {}, parents = {};
const c_invalidDialogControlId = -1, c_invalidDialogId = -1;
const IntToString = String;
function DataTableValueExists(_,k){return k in data}
function DataTableGetInt(_,k){return data[k] || 0}
function DataTableSetInt(_,k,v){data[k]=v}
function DataTableValueRemove(_,k){delete data[k]}
function DataTableSetString(_,k,v){throw Error(v)}
function UMSX_Key(k,old,v){data['UMS.key.'+k]=v}
function UMS_RegisterControl(k,id){bindings[k]=id}
function UMS_RegisterDialog(k,id){bindings[k]=id}
function DialogControlGetDialog(id){return parents[id]}
function UMSL47_ForgetControl(id){delete parents[id]}
function UMSX_DialogDestroy(id){if(id!==2)throw Error('wrong generation')}
for(let n=0;n<100;n++){
    UMSF50_Keep('@key');
    data['UMS.art.@key_Old1']=panel.win;
    data['UMS.art.@key']=1;
    panel.win=2;
    panel.grid=[20,21,22];
    panel.tip=[23,24];
    for(let i=20;i<=24;i++) parents[i]=2;
    if(!UMSF49_ArtTrim@key(0) || panel.win!==1)throw Error('stale window');
    for(let i=0;i<5;i++){
        const key=i<3?'@grid_'+i:'@tip_'+(i-3);
        if(bindings[key]!==10+i || panel.grid.concat(panel.tip)[i]!==10+i || parents[20+i])
            throw Error('wrong slot '+key);
    }
}
