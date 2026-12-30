// Engine and bank doubles. The region, recipe and restore functions below
// are emitted by the same Rust generators that produce the linked script.
const bank=new Map(), live=new Set(), errors=[];
const placed={id:PLACED_ID}, RegionFromId=id=>id===placed.id?placed:null;
const Point=(x,y)=>({x,y}), PointGetX=p=>p.x, PointGetY=p=>p.y;
const RegionRect=(x,y,a,b)=>({lo:Point(x,y),hi:Point(a,b)});
const RegionGetBoundsMin=r=>r.lo, RegionGetBoundsMax=r=>r.hi;
const DataTableSetString=(_,key,msg)=>errors.push([key,msg]);
const IntToString=String, UMS_GetMappedPlayer=p=>p;
const libA55E0401_gf_GuiGet=k=>bank.has(k)?String(bank.get(k)):"";
const UMS_SaveInt=(k,v)=>bank.set("I"+k,v), UMS_LoadInt=k=>bank.get("I"+k)??0;
const UMS_SavePoint=(k,v)=>bank.set("P"+k,v), UMS_LoadPoint=k=>bank.get("P"+k)??null;
const UMS_SaveBool=(k,v)=>bank.set("B"+k,+v), UMS_LoadBool=k=>!!bank.get("B"+k);
let last=null, known=null, gate=null;
function VisRevealerCreate(player,area){
    last={player,area,on:true};
    live.add(last);
    return last;
}
const VisRevealerLastCreated=()=>last;
function VisRevealerEnable(h,on){ expect(live.has(h),"inactive handle"); h.on=on; }
function VisRevealerDestroy(h){ expect(live.delete(h),"double retirement"); }
function expect(ok,what){ if(!ok) throw Error(what+" "+JSON.stringify(errors)); }

/* EMITTED */

for(let run=0;run<100;run++){
    bank.clear();
    const shape=()=>RegionRect(-run,2,20,30+run);
    gate=UMSF50_RecordRect_FIELD_KEY(UMSR47_RegionRect(-run,2,20,30+run));
    const original=gate;
    for(let i=0;i<300;i++) UMSR47_RegionRect(i,0,i+1,1);
    expect(UMSR47_Recipe(gate)===2,"published rectangle evicted");
    UMSF49_MixedSave_FIELD_KEY("area",gate);
    expect(UMSF49_MixedValid_FIELD_KEY("area"),"field preflight");
    const eye=UMSR47_VisRevealerCreate(1,gate);
    UMSR47_SaveVision();
    expect(!errors.length && UMSR47_ValidateVision(),"vision preflight");
    UMSR47_VisRevealerDestroy(eye);

    gate=known=placed;
    expect(UMSR47_Recipe(gate)===4,"placement must precede geometry");
    expect(UMSR47_Recipe(original)===0,"stale witness");
    gate=UMSF49_MixedLoad_FIELD_KEY("area",gate);
    UMSR47_LoadVision();
    const restored=UMSR47_VisRevealerLastCreated();
    expect(live.size===1 && live.has(restored) && restored.on,"restored revealer");
    expect(gate!==original && JSON.stringify(gate)===JSON.stringify(shape()),"field bounds");
    expect(JSON.stringify(restored.area)===JSON.stringify(shape()),"revealer bounds");
    UMSR47_VisRevealerDestroy(restored);
    expect(UMSR47_Recipe(gate)===2,"restore did not republish the rectangle");
    UMSF49_MixedSave_FIELD_KEY("again",gate);
    expect(!errors.length && UMSF49_MixedValid_FIELD_KEY("again"),"recapture");

    const prior=gate;
    gate=shape();
    expect(UMSR47_Recipe(gate)===0 && UMSR47_Recipe(prior)===0,"foreign or stale handle");
    UMSF49_MixedSave_FIELD_KEY("foreign",gate);
    expect(errors.length===1 && errors.pop()[0]==="UMS.Block","accepted foreign geometry");
    gate=null;
    expect(UMSR47_Recipe(gate)===0 && live.size===0,"null or leaked revealer");
}
