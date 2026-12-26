// Engine boundary for one native image per window. Layout is fixed in
// this family. All dynamic properties travel through the mod's codecs.
const c_triggerControlTypeButton=1,c_triggerControlTypeEditBox=4,
      c_triggerControlTypeSlider=7,c_triggerControlTypeProgressBar=8,
      c_triggerControlTypeListBox=5,c_triggerControlTypePulldown=6,
      c_triggerControlPropertyImage=4,c_triggerControlPropertyBlendMode=30;
let uxSkipped=0,uxUnknown=0,uxReplayed=0,uxHeld=false;
const BoolToInt=Number;
function UMS_SaveReal(k,v){bank["F"+k]=v;}
function UMS_LoadReal(k){return bank["F"+k]??0;}
function UMS_SaveString(k,v){bank["S"+k]=v;}
function UMS_LoadString(k){return bank["S"+k]??"";}
function DataTableSetFixed(_,k,v){bindings.set(k,v);}
function DataTableGetFixed(_,k){return bindings.get(k)??0;}
const DataTableGetInt=DataTableGetFixed,DataTableSetInt=DataTableSetFixed;
function DataTableGetString(_,k){return bindings.get(k)??"";}
function UMSX_StandardControl(id){return DialogControlGetType(id)===2;}
function UMSX_Layout(){}
function UMSX_DeferLayout(){}
function UMSX_MarkFade(){}
function createImage(id){
    badges[id]={seats:{}};
    for(const p of players){
        badges[id].seats[p]={w:0,h:0,art:"",blend:0,enabled:true,visible:true,fade:[0,0]};
        const k="UMS.ui."+id+"."+p;
        for(const [suffix,value] of Object.entries({W:0,H:0,Image:"",Prop:2048,Prop2048:0}))
            bindings.set(k+suffix,value);
    }
}
function setProperty(id,group,field,suffix,value){
    for(const p of players)if(PlayerGroupHasPlayer(group,p)){
        badges[id].seats[p][field]=value;
        bindings.set("UMS.ui."+id+"."+p+suffix,value);
    }
}
function UMSX_DialogControlSetSize(id,group,w,h){
    setProperty(id,group,"w","W",w);
    setProperty(id,group,"h","H",h);
}
function UMSX_DialogControlSetVisible(id,group,v){setProperty(id,group,"visible","V",v);}
function UMSX_DialogControlSetEnabled(id,group,v){setProperty(id,group,"enabled","E",v);}
function DialogControlIsVisible(id,p){return badges[id].seats[p].visible;}
function DialogControlIsEnabled(id,p){return badges[id].seats[p].enabled;}
function DialogControlGetWidth(id,p){return badges[id].seats[p].w;}
function DialogControlGetHeight(id,p){return badges[id].seats[p].h;}
function DialogControlFadeTransparency(id,group,delay,target){
    for(const p of players)if(PlayerGroupHasPlayer(group,p))badges[id].seats[p].fade=[delay,target];
}
function UMSX_DialogControlSetPropertyAsString(id,prop,group,v){
    requireOK(prop===4,"bad artwork property");
    setProperty(id,group,"art","Image",v);
}
function UMSX_DialogControlSetPropertyAsInt(id,prop,group,v){
    requireOK(prop===30,"bad blend property");
    setProperty(id,group,"blend","Prop2048",v);
}
function DialogControlGetPropertyAsInt(id,prop,p){
    requireOK(prop===30,"unexpected integer read");
    return badges[id].seats[p].blend;
}
function UMSX_libNtve_gf_SetDialogItemImage(id,value,group){
    UMSX_DialogControlSetPropertyAsString(id,4,group,value);
}
function UMSX_libNtve_gf_SetDialogItemBlendMode(id,value,group){
    UMSX_DialogControlSetPropertyAsInt(id,30,group,value);
}
