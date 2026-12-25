// Native boundaries for the real ums_panelIO codec. Certified player-image
// windows have fixed geometry, absolute anchors and no mounting or XML.
const ums_report=0,ums_prompt=0,ums_dialog=0,ums_progress=0,ums_shade=0;
const ums_src=1,ums_sec="probe",ums_num=String,ums_fix=String;
const libA55E0401_gf_GuiGet=ums_get,libA55E0401_gv_ums_src=ums_src,libA55E0401_gv_ums_sec=ums_sec;
function UMSX_TableKey(key){requireOK(key.startsWith("UMS."),"unexpected probe key");return key;}
const StringToInt=Number,c_playerTypeUser=1,c_playerStatusActive=1;
function PlayerType(p){return players.includes(p)?1:0;}
function PlayerStatus(p){return players.includes(p)?1:0;}
let ums_dest=[],ums_unverified=0,ums_panelsApplied=0;
function ums_bit(v){return v?"1":"0";}
function ums_put(k,v){bank[k]=v;}
function ums_get(k){return bank[k]??"";}
function StringWord(s,n){return s.split(" ")[n-1]??"";}
function ums_i(s,n){return Number(StringWord(s,n));}
const ums_f=ums_i;
function UMSX_BankKeyExists(_,section,key){return key.startsWith('I')?key.slice(1) in bank:key in bank;}
function UMSX_BankValueSetFromText(_,section,key,value){bank[key]=value;}
function UMSX_BankValueGetAsText(_,section,key){return bank[key];}
function UMSX_DialogMountIO(){}
let ums_overlays=[],ums_overlayVisible=[];
let libA55E0401_gv_ums_overlayVisible=ums_overlayVisible;
let libA55E0401_gv_ums_masked=false,libA55E0401_gv_ums_browsing=[];
function libA55E0401_gf_GuiHuman(p){return players.includes(p);}
function libA55E0401_gf_GuiOverlaySeat(i,p,v){ums_overlaySeat(i,p,v);}
function UMSX_OverlayIndex(id){return ums_overlays.indexOf(id);}
function DialogIsVisible(id,p){return views[id].seats.includes(p);}
function PlayerGroupSingle(p){return [p];}
function curtain(hide){
    if(hide){
        ums_overlays=Object.values(registeredWindows).filter(id=>id>0);
        ums_overlayVisible.fill(0);
    }
    libA55E0401_gv_ums_masked=hide;
    for(let i=0;i<ums_overlays.length;i++)
        for(const p of players)ums_layerDialog(i,p,[p],hide);
}
function DialogIsImageVisible(id){return views[id].background;}
function DialogIsEnabled(id){return views[id].enabled;}
function DialogSetEnabled(id,v){views[id].enabled=v;}
function DialogIsModal(id){return views[id].args[5];}
function DialogGetWidth(id){return views[id].args[0];}
function DialogGetHeight(id){return views[id].args[1];}
function DialogGetAnchor(id){return views[id].args[2];}
function DialogGetOffsetX(id){return views[id].args[3];}
function DialogGetOffsetY(id){return views[id].args[4];}
function DialogSetPosition(id,a,x,y){views[id].args.splice(2,3,a,x,y);}
function DialogSetSize(id,w,h){views[id].args.splice(0,2,w,h);}
function DialogIsOffscreen(){return false;}
function DialogIsFullscreen(){return false;}
function DialogGetRelativeDialog(){return 0;}
function DialogGetRelativeAnchor(){return 0;}
function DialogGetRenderPriority(){return 0;}
function DialogGetChannel(){return 0;}
function DialogGetImage(){return "";}
function DialogGetTitle(){return "";}
function DialogSetTitle(){}
function DialogGetTransparency(){return 0;}
function DialogSetTransparency(){}
// The probe isolates one family of at most 16 slots per refresh.
let uwButtonCount=0,uwButtonIds=[],uwButtonKeys=[];
function transferPanels(write){
    uwButtonCount=0;
    refresh();
    ums_dest=routing;
    const masked=write ? stop%2===0 : true;
    if(masked)curtain(true);
    for(let i=0;i<windows.length;i++){
        const key=windowKey+"_"+i;
        const id=registeredWindows[key]||0;
        requireOK(id===Math.max(0,windows[i]),"stale window registration "+key);
        requireOK((registeredImages[imageKey+"_"+i]||0)===Math.max(0,images[i]),"stale image registration "+key);
        if(id>0)ums_panelIO(id,"dialog_"+key,write);
    }
    if(!write)readback();
    if(masked){
        requireOK(ums_overlays.every(id=>views[id].seats.length===0),"window escaped curtain");
        curtain(false);
    }
    requireOK(ums_unverified===0,"unverified player window");
}

// Corrupt one component at a time while the other bank sections remain intact.
function checkPanelDamage(){
    const i=windows.findIndex(id=>id>0);
    if(i<0)return;
    const key="dialog_"+windowKey+"_"+i;
    for(const field of [key,"layout"+key,"img"+key,"NameUI"+key]){
        const original=bank[field];
        delete bank[field];
        let caught=false;
        try{preflight();}
        catch(e){if(!String(e).includes("UMS.Block Missing or inconsistent player window"))throw e;caught=true;}
        finally{bank[field]=original;}
        requireOK(caught,"accepted missing "+field);
    }
    const j=images.findIndex(id=>id>0);
    if(j<0)return;
    const prefix=imageKey+"_"+j+"u";
    const type=Object.keys(bank).find(k=>k.startsWith(prefix)&&k.endsWith("Type")&&bank[k]);
    requireOK(type,"image has no saved player");
    const row=type.slice(0,-4);
    for(const field of [row+"Flags","B"+row+"HasW","B"+row+"HasImage",row+"W",row+"H","S"+row+"Image"]){
        const original=bank[field];
        delete bank[field];
        let caught=false;
        try{preflight();}
        catch(e){if(!String(e).includes("UMS.Block Missing player image properties"))throw e;caught=true;}
        finally{bank[field]=original;}
        requireOK(caught,"accepted missing "+field);
    }
}
