const bank=new Map(), live=new Set(), errors=[];
let umsv47Top=0,umsv47ReplayTop=0,umsv47Recent=0,umsv47Lost=false;
for(const name of ["Live","Replay","Kind","Model","Point","Attach","Host","Face","Loop","SavedSlot","Length","Written"])
    globalThis["umsv47"+name]=Array(2049).fill(0);
const umsv47Message=Array.from({length:2049},()=>[]);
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
    UMSV47_ActorSend(value,"SetScale 2");
    UMSV47_ActorSend(value,"SetHeight -10");
    UMSV47_Begin(true);
    UMSV58_Capture("before",value,kind);
    value=UMSV58_End(value,"Destroy Immediate");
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
        check(live.size===1 && value.point.x===3 && value.messages.join()==="SetScale 2,SetHeight -10");
        if(n%2===0)value=UMSV58_End(value,"Destroy");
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
UMSV58_Capture("lost",{},1);
check(!bank.has("Ilost") && errors.length===1 && errors[0][0]==="UMS.Block");
