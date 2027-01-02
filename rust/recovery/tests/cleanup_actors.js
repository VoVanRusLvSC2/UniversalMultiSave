const bank=new Map(), live=new Set(), errors=[];
let umsv47Top=0,umsv47ReplayTop=0,umsv47Recent=0,umsv47Lost=false;
for(const name of ["Live","Replay","Kind","Model","Point","Attach","Host","Face","Loop","SavedSlot","Length","Written"])
    globalThis["umsv47"+name]=Array(2049).fill(0);
const umsv47Message=Array.from({length:2049},()=>[]);
const umsv65Owner=Array(2049).fill("");
for(const [ty,tag] of Object.entries({Int:"I",String:"S",Point:"P"})) {
    globalThis["UMS_Save"+ty]=(key,value)=>bank.set(tag+key,value);
    globalThis["UMS_Load"+ty]=key=>bank.get(tag+key)??0;
}
const libA55E0401_gf_GuiGet=k=>String(bank.get(k)??""), IntToString=String;
const UMSV47_Tuple=s=>s!=="",StringWord=(msg,n)=>msg.split(" ")[n-1];
function DataTableSetString(_,key,error){errors.push([key,error]);}
const Point=(x,y)=>({x,y,h:0,f:0}),PointGetX=p=>p.x,PointGetY=p=>p.y;
const PointGetHeight=p=>p.h,PointGetFacing=p=>p.f,PointSetFacing=(p,f)=>p.f=f,PointSetHeight=(p,h)=>p.h=h;
function check(ok){if(!ok) throw Error("Actor replay failure "+JSON.stringify(errors));}
function create(model,point){const v={model,point,messages:[]};live.add(v);return v;}
const libNtve_gf_CreateActorAtPoint=create,libNtve_gf_CreateModelAtPoint=create;
function libNtve_gf_KillModel(value){ check(value!=null && live.delete(value)); }
function ActorSend(value,msg){
    check(live.has(value));
    if(msg.startsWith("Destroy"))live.delete(value);
    else value.messages.push(msg);
}
for (const kind of [1,2]) {
    const make=kind===1?UMSV47_libNtve_gf_CreateActorAtPoint:UMSV47_libNtve_gf_CreateModelAtPoint;
    const pos=Point(3,5);
    let value=make("effect",pos);
    pos.x=11;
    UMSV47_ActorSend(value,"SetTintColor 255,255,0");
    UMSV47_ActorSend(value,"SetScale 2");
    UMSV47_ActorSend(value,"SetHeight -10");
    UMSV47_Begin(true);
    UMSV58_Capture("before",value,kind);
    value=kind===2?UMSV58_EndModel(value):UMSV58_End(value,"Destroy Immediate");
    check(value===null && live.size===0);
    UMSV47_Begin(true);
    UMSV58_Capture("after",value,kind);
    check(UMSV47_Record("after") && UMSV58_Closed("after",kind));
    check(!UMSV58_Closed("before",3-kind));
    for(let n=0;n<100;n++){
        UMSV47_Begin(false);
        check(UMSV47_Record("before") && UMSV58_Closed("before",kind));
        value=UMSV47_Load("before");
        check(UMSV47_Matches("before",value) && value===UMSV47_Load("before"));
        check(live.size===1 && value.point.x===3 && value.messages.join()==="SetTintColor 255,255,0,SetScale 2,SetHeight -10");
        if(n%2===0){
            value=kind===2?UMSV58_EndModel(value):UMSV58_End(value,"Destroy");
            if(kind===2)check(UMSV58_EndModel(value)===null);
        }
        UMSV47_Begin(false);
        value=UMSV47_Load("after");
        check(live.size===0 && UMSV47_Matches("after",value));
        check(UMSV58_End(value,"Destroy Immediate")===null);
    }
    bank.set("Iafter",-1);
    check(!UMSV58_Closed("after",kind));
    bank.delete("Iafter");
    check(!UMSV58_Closed("after",kind));
    check(errors.length===0);
}
const c_animNameDefault="Default", c_animFlagPlayForever=1, c_animTimeDefault=0;
const libNtve_gf_PlayAnimation=(actor,name,props)=>actor.animation=props;
const libNtve_gf_AttachActorToUnit=(host,model,socket)=>Object.assign(create(model,null),{host,socket});
const libNtve_gf_AttachModelToUnit=libNtve_gf_AttachActorToUnit;
const StringToInt=Number,UnitIsValid=u=>u.valid;
let restored;
const UMS_SaveUnit=(key,u)=>bank.set("R"+key,u.stable);
const UMS_LoadUnit=key=>bank.get("R"+key)===restored.stable?restored:null;
for(const kind of [4,5]){
    const attach=kind===4?UMSV47_libNtve_gf_AttachActorToUnit:UMSV47_libNtve_gf_AttachModelToUnit;
    const host={stable:7,valid:true};
    UMSV47_Begin(false);
    let value=attach(host,"Orb","Origin");
    UMSV47_ActorSend(value,"SetScale 0.3");
    UMSV47_libNtve_gf_PlayAnimation(value,"Default","Stand",1,0);
    UMSV47_Begin(true);
    UMSV58_Capture("attached",value,kind);
    const key="Visual47_"+bank.get("Iattached");
    check(UMSV47_Record("attached")&&UMSV58_Closed("attached",kind));
    check(!UMSV58_Closed("attached",9-kind));
    UMSV47_ActorSend(value,"Destroy Immediate");
    value=null;
    UMSV47_Begin(true);
    UMSV58_Capture("cleared",value,kind);
    for(let n=0;n<100;n++){
        restored={stable:7,valid:true};
        UMSV47_Begin(false);
        value=UMSV47_Load("attached");
        check(UMSV47_Matches("attached",value)&&UMSV47_Load("attached")===value);
        check(live.size===1&&value.host===restored&&value.socket==="Origin");
        check(value.animation==="Stand"&&value.messages.join()==="SetScale 0.3");
        UMSV47_Begin(false);
        check(UMSV47_Load("cleared")===null&&live.size===0);
    }
    bank.delete("R"+key);
    check(!UMSV47_Record("attached")&&errors.length===0);
    UMSV47_Begin(true);
    host.valid=false;
    UMSV58_Capture("invalid",attach(host,"Orb","Origin"),kind);
    check(!bank.has("Iinvalid")&&errors.length===1&&errors.pop()[0]==="UMS.Block");
}
// The older invocation and the newer invocation initially share an array
// index, but only the newer one shares its handle with the current field.
const uwFirst=1,uwNextPark=[0,2,3,0],uwOwner=[0,11,11,99];
const uwDataactor1=[],uwDataactor1Saved=[],UMSV63_Owner=n=>n===11;
UMSV47_Begin(false);
const makeBeam=()=>UMSV47_libNtve_gf_CreateModelAtPoint("Beam",Point(1,2));
uwDataactor1[1]=makeBeam();
uwDataactor1[2]=makeBeam();
UMSV47_ActorSend(uwDataactor1[2],"SetRotation 0 0 -1 0 0 -1");
UMSV47_Begin(true);
UMSV58_Capture("shared",uwDataactor1[2],2);
UMSV63_Field(1,"old",true);
UMSV63_Field(2,"new",true);
check(UMSV63_Check("old")&&UMSV63_Check("new")&&bank.get("Inew")===bank.get("Ishared"));
for(let n=0;n<100;n++){
    UMSV47_Begin(false);
    let active=UMSV47_Load("shared");
    UMSV63_Field(1,"old",false);
    UMSV63_Field(2,"new",false);
    check(live.size===2 && active===uwDataactor1[2] && active!==uwDataactor1[1]);
    check(active.messages.length===1 && active.messages[0].startsWith("SetRotation"));
    active=UMSV63_Finish(active,uwDataactor1[1],"Destroy");
    check(live.size===1&&live.has(active));
    const local=active;
    if(n%2===0){
        uwDataactor1[3]=local;
        active=UMSV63_Detach(active,"Destroy");
        check(uwDataactor1[2]===null&&uwDataactor1[3]===local);
        UMSV47_Begin(true);
        UMSV63_Field(2,"gone",true);
        check(UMSV63_Check("gone")&&bank.get("Igone")===0);
    }
    active=UMSV63_Finish(active,local,"Destroy");
    check(active===null && live.size===0 && errors.length===0);
}
bank.delete("Inew");
check(!UMSV63_Check("new")&&errors.pop()[0]==="UMS.Block");
// A non-looping animation cancels the loop, and must not fire again on load.
let animated=makeBeam();
UMSV47_libNtve_gf_PlayAnimation(animated,"Default","Work",1,0);
UMSV47_Begin(true);
UMSV58_Capture("loop",animated,2);
UMSV47_Begin(false);
animated=UMSV47_Load("loop");
check(animated.animation==="Work");
UMSV47_libNtve_gf_PlayAnimation(animated,"Default","End",0,0);
UMSV47_Begin(true);
UMSV58_Capture("end",animated,2);
UMSV47_Begin(false);
animated=UMSV47_Load("end");
check(!animated.animation && UMSV47_Matches("end",animated) && errors.length===0);
// A cell can be overwritten repeatedly without removing its prior models.
// Losing the newest host retires just that binding, not older live hosts.
UMSV47_Begin(false);
const attachModel=(host,model)=>UMSV65_Publish("slot",UMSV47_libNtve_gf_AttachModelToUnit(host,model,"Origin"));
restored={stable:12,valid:true};
const gone={stable:14,valid:true};
const oldest=attachModel(restored,"oldest");
UMSV47_ActorSend(oldest,"SetScale 2");
attachModel(restored,"older");
let latest=attachModel(restored,"new");
UMSV47_Begin(true);
UMSV65_Capture("slot",latest);
check(UMSV65_Closed("slot") && bank.get("IslotCount65")===2);
for(let n=0;n<100;n++){
    UMSV47_Begin(false);
    restored={stable:12,valid:true};
    latest=UMSV65_Load("slot");
    check(UMSV47_Matches("slot",latest) && latest.model==="new" && latest.host===restored);
    check(live.size===3 && [...live][0].messages.join()==="SetScale 2");
    UMSV47_Begin(true);
    UMSV65_Capture("slot",latest);
    check(UMSV65_Closed("slot") && bank.get("IslotCount65")===2 && !errors.length);
}
latest=attachModel(gone,"gone");
gone.valid=false;
UMSV47_Begin(true);
UMSV65_Capture("slot",latest);
check(UMSV65_Closed("slot") && bank.get("IslotCount65")===3 && bank.get("Islot")===0);
UMSV47_Begin(false);
check(UMSV65_Load("slot")===null && live.size===3 && !errors.length);
for (const [k,v] of [["IslotOld65_1",1],["IslotCount65",2049],["Islot",1],["SOwner65_1","peer"],["SVisual47_1At",""],["IVisual47_1",4]]) {
    const prior=bank.get(k);
    bank.set(k,v);
    check(!UMSV65_Closed("slot"));
    bank.set(k,prior);
}
bank.delete("IslotCount65");
check(!UMSV65_Closed("slot"));
UMSV58_Capture("lost",{},1);
check(!bank.has("Ilost") && errors.length===1 && errors[0][0]==="UMS.Block");
