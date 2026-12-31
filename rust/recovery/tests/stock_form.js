const data={},bindings={},parents={},errors=[];
const c_invalidDialogControlId=-1,c_invalidDialogId=-1,IntToString=String;
let form=1,toggle=10,button=11;
function DataTableValueExists(_,k){return k in data}
function DataTableGetInt(_,k){return data[k]||0}
function DataTableSetInt(_,k,v){data[k]=v}
function DataTableValueRemove(_,k){delete data[k]}
function DataTableSetString(_,k,v){errors.push([k,v])}
function UMSX_Key(k,old,v){data["UMS.key."+k]=v}
function UMS_RegisterControl(k,id){bindings[k]=id}
function UMS_RegisterDialog(k,id){bindings[k]=id}
function DialogControlGetDialog(id){return parents[id]}
function UMSL47_ForgetControl(id){delete parents[id]}
function UMSX_DialogDestroy(id){if(id!==form)throw Error("wrong window")}
function UMS_LoadBool(key){return data[key]}
function libA55E0401_gf_GuiGet(k){return data[k]??""}
function check(v){if(!v)throw Error("form mismatch "+JSON.stringify(errors))}
data["@keyLive"]=true;
data["I@keyLife"]="2";
data["I@toggleRaw48"]="9";
parents[10]=parents[11]=1;
for(let i=0;i<100;i++){
    check(UMSF57_ConditionalRaw("@key","@toggle",7));
    check(UMSF50_ConditionalPair("@key",form,toggle,true));
    UMSF50_Keep("@key");
    data["UMS.art.@key_Old1"]=form;
    data["UMS.art.@key"]=1;
    form=2; toggle=20;button=21;
    parents[20]=parents[21]=2;
    check(UMSF49_ArtTrim@key(0));
    check(form===1&&toggle===10&&button===11&&bindings["@toggle"]===10&&bindings["@button"]===11);
    check(!parents[20]&&!parents[21]&&UMSF50_ConditionalPair("@key",form,button,false));
}
check(!errors.length);
delete data["I@toggleRaw48"];
check(!UMSF57_ConditionalRaw("@key","@toggle",7)&&errors.pop()[0]==="UMS.Block");
parents[button]=2;
UMSX_Retire@key();
check(form===1&&toggle===10&&button===11&&errors.pop()[0]==="UMS.VerifyError");
parents[button]=1;
UMSX_Retire@key();
data["@keyLive"]=false;
data["I@keyLife"]="1";
data["I@toggleRaw48"]="1";
check(UMSF57_ConditionalRaw("@key","@toggle",7));
check(UMSF50_ConditionalPair("@key",form,toggle,false)&&form===-1&&toggle===-1&&button===-1);
check(!errors.length);
