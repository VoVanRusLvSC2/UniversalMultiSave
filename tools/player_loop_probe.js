// Isolated QuickJS mocks. No host callbacks or access to game data.
const windows=[],images=[],audience=[],players=[1,2,3], IntToString=String;
const c_invalidDialogId=-1,c_invalidDialogControlId=-1,c_triggerControlTypeImage=2;
const c_anchorCenter=1,c_anchorBottomLeft=2,c_anchorTopLeft=3;
let bank,owner,views,badges,serial=0,lastWindow,lastImage,checkpoint,stop,visits,claim,restoring;
let uwDataint1=[],uwDataplayergroup1=[],uwHandoff=[],uwHandoffChild=[],uwParentId=[],uwStep=[],uwDeadline=[];
function requireOK(ok,msg){if(!ok)throw Error(msg);}
function UMS_IsLoading(){return false;}
function UMSX_Held(){return false;}
function GameGetMissionTime(){return 10;}
function PlayerGroupActive(){return players.slice();}
function PlayerGroupNextPlayer(group,p){return group.find(x=>x>p)??-1;}
let uwOwner=[],routing,c_maxPlayers=16;
function PlayerGroupHasPlayer(group,p){return group.includes(p);}
function PlayerGroupEmpty(){return [];}
function PlayerGroupAdd(group,p){if(!group.includes(p))group.push(p);group.sort((a,b)=>a-b);}
function UMS_GetMappedPlayer(p){return routing[p]??p;}
function PlayerGroupAll(){return "all";}
function UMSW_Claim(){return claim;}
function UMSW_Parent(){return 0;}
function UMSW_Park(id,pc,delay){uwStep[1]=pc;uwDeadline[1]=delay;return 1;}
function UMSW_Sleep(){
    if(!restoring && ++visits===stop){
        save();transferPanels(true);fields(1,"UW18_1_",true);groupSave();
        UMS_SaveInt("UW18Count",1);
        UMS_SaveInt("UW18_1_owner",uwOwner[1]);
        UMS_SaveInt("UW18_1_step",uwStep[1]);
        requireOK(preflight(),"preflight");
        checkPanelDamage();
        checkpoint={seat:uwDataint1[1],group:uwDataplayergroup1[1].slice(),pc:uwStep[1],
                    delay:uwDeadline[1]};
    }
    return true;
}
function copy(obj){return JSON.parse(JSON.stringify(obj));}
function DialogCreate(...args){
    lastWindow=++serial;
    views[lastWindow]={args,background:true,enabled:true,seats:[]};
    return lastWindow;
}
function UMSX_DialogControlCreate(panel,type){
    requireOK(views[panel]&&type===2,"invalid image parent");
    lastImage=++serial;
    owner[lastImage]=panel;
    badges[lastImage]={};
    return lastImage;
}
function DialogLastCreated(){return lastWindow;}
function DialogControlLastCreated(){return lastImage;}
function DialogControlGetDialog(id){return owner[id];}
function DialogControlGetType(id){requireOK(badges[id],"missing image");return 2;}
function DialogSetImageVisible(id,v){views[id].background=v;}
function DialogSetVisible(id,seat,v){
    const seats=new Set(views[id].seats);
    for(const p of seat==="all"?players:seat){
        if(v)seats.add(p);else seats.delete(p);
    }
    views[id].seats=[...seats].sort((a,b)=>a-b);
}
function UMSX_DialogControlSetSize(id,...args){badges[id].size=args;}
function UMSX_DialogControlSetVisible(id,...args){badges[id].visible=args;}
function UMSX_Fade(id,...args){badges[id].fade=args;}
const c_triggerBlendModeNormal=0,c_triggerBlendModeMultiply=1,c_triggerBlendModeLighten=2,
      c_triggerBlendModeDarken=3,c_triggerBlendModeAdd=4,c_triggerBlendModeSubtract=5,c_triggerBlendModeAlpha=6;
function UMSX_libNtve_gf_SetDialogItemBlendMode(id,value,group){
    requireOK(badges[id] && Number.isInteger(value) && value>=0 && value<=6,"invalid blend");
    badges[id].blend=[value,group];
}
function UMSX_libNtve_gf_SetDialogItemImage(id,...args){badges[id].art=args;}
function UMS_SaveInt(k,v){bank[k]=v;}
function UMS_SaveBool(k,v){bank["B"+k]=v;}
function UMS_LoadBool(k){return bank["B"+k]||false;}
function UMS_LoadInt(k){return bank[k]||0;}
let bindings,registeredWindows,registeredImages;
function DataTableValueExists(_,key){return bindings.has(key);}
function DataTableSetBool(_,key,value){if(value)bindings.add(key);}
function DataTableValueRemove(_,key){bindings.delete(key);}
function UMS_RegisterControl(key,id){registeredImages[key]=id;}
function UMS_RegisterDialog(key,id){registeredWindows[key]=id;}
function UMSL47_ForgetControl(){}
function remapView(saved){
    const value=copy(saved);
    if(value.seats)value.seats=value.seats.map(UMS_GetMappedPlayer).sort((a,b)=>a-b);
    if(value.visible && Array.isArray(value.visible[0]))
        value.visible[0]=value.visible[0].map(UMS_GetMappedPlayer);
    return value;
}
function UMSX_Control(key,id,write){
    if(write){
        bank[key]=copy(badges[id]);
        bank[key+"Seats48"]=1;
        for(const seat of players){
            bank[key+"Seats48"]|=1<<seat;
            bank[key+"u"+seat+"Type"]=c_triggerControlTypeImage+1;
        }
    }
    else badges[id]=remapView(bank[key]);
}
function UMSX_CheckStartupImage47(k,id){requireOK(badges[id]&&bank[k],"missing journal");}
function DataTableSetString(_,key,msg){throw Error(key+" "+msg);}
function UMSX_DialogDestroy(id){
    requireOK(!Object.values(owner).includes(id),"live child at retirement");
    delete views[id];
}
function DialogControlDestroy(id){delete owner[id];delete badges[id];}
function reset(n){
    bindings=new Set();registeredWindows={};registeredImages={};
    owner={};views={};badges={};lastWindow=-1;lastImage=-1;
    for(let i=0;i<n;i++){windows[i]=-1;images[i]=-1;audience[i]=[i];}
}
function state(){
    requireOK(Object.keys(views).length===players.length && Object.keys(badges).length===players.length,"object leak");
    return JSON.stringify(players.map(p=>{
        requireOK(owner[images[p]]===windows[p] && views[windows[p]],"crossed owner");
        return [views[windows[p]],badges[images[p]]];
    }));
}
function probe(n,workerId){
    uwOwner[1]=workerId;
    let total=0;
    for(stop=1;;stop++){
        routing=[0,1,2,3];reset(n);bank={};visits=0;claim=0;restoring=false;checkpoint=null;
        run();
        const expected=state();
        if(!checkpoint)break;
        total++;
        for(routing of [[0,1,2,3],[0,3,1,2]])for(const fresh of [false,true]){
            if(fresh)reset(n);
            restoring=true;
            restore();
            transferPanels(false);
            claim=1;
            uwStep[1]=checkpoint.pc;uwDeadline[1]=checkpoint.delay;
            uwDataint1[1]=-999;uwDataplayergroup1[1]=null;
            for(let i=0;i<n;i++)audience[i]=[UMS_GetMappedPlayer(i)];
            fields(1,"UW18_1_",false);groupRestore();
            requireOK(uwDataint1[1]===checkpoint.seat,"wrong cursor");
            requireOK(JSON.stringify(uwDataplayergroup1[1])===JSON.stringify(checkpoint.group),"wrong group");
            uwHandoff[1]=0;
            requireOK(rebind(1,checkpoint.pc),"unbound pending handle");
            lastWindow=-1;lastImage=-1;
            run();
            const mapped=JSON.parse(expected).map(pair=>pair.map(remapView));
            requireOK(state()===JSON.stringify(mapped),"trace differs at "+stop+" pc "+checkpoint.pc+" fresh "+fresh);
        }
    }
    requireOK(total>0,"no suspensions");
    return total;
}
