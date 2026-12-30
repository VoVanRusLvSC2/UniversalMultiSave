// Execute the actual phase 17, 18 and 19 bodies in restore order.
const c_maxPlayers=4, bank=new Map(), actual=[], keys=[];
const Point=(x,y)=>[x,y], PointGetX=p=>p[0], PointGetY=p=>p[1];
const RegionRect=(x,y,a,b)=>[Point(x,y),Point(a,b)], RegionEntireMap=()=>RegionRect(0,0,200,200);
const RegionGetBoundsMin=r=>r[0], RegionGetBoundsMax=r=>r[1];
const PlayerGroupSingle=p=>[p], PlayerGroupAll=()=>[1,2,3], PlayerGroupHasPlayer=(g,p)=>g.includes(p);
const IntToString=String, UMS_GetMappedPlayer=p=>[0,2,3,1][p];
const UMS_SaveInt=(k,v)=>bank.set(k,v), UMS_LoadInt=k=>bank.get(k);
const UMS_SavePoint=UMS_SaveInt, UMS_LoadPoint=UMS_LoadInt;
const UMSX_LoadCoverage=()=>{}, UMSX_LoadPresentation=()=>keys.length, UMSX_Read=i=>keys[i]??"";
const UMSX_Result=ok=>{if(!ok) throw Error("missing recipe");};
let masks=0;
function TerrainShowRegion(area,visible){ if(!visible) masks++; }
function CameraSetBounds(group,r,option){
    for(const seat of group) actual[seat]=[...r[0],...r[1],option].join();
}
function expect(ok,what){ if(!ok) throw Error(what+" "+JSON.stringify(actual)); }

/* EMITTED */

const observed=USE_OBSERVER, set=observed?UMS49_CameraSetBounds:CameraSetBounds;
const world="0,0,200,200,true", solo="0,0,200,200,false", box="2,3,40,60,false";
for(const lastConstant of [false,true]){
    masks=0;
    keys.length=0;
    set(PlayerGroupAll(),RegionEntireMap(),true);
    keys.push("world","mask");
    const shape=RegionRect(2,3,40,60);
    set([1,2],shape,false);
    shape[1][0]=100;
    if(lastConstant){
        set(PlayerGroupSingle(2),RegionEntireMap(),false);
        keys.push("solo");
    }
    if(observed) expect(UMS49_CameraIO(true),"capture");
    for(let i=0;i<2;i++){
        set(PlayerGroupAll(),RegionRect(4,4,50,50),true);
        UMSX_Repaint(false,true);
        if(observed) expect(UMS49_CameraRestore(false,true),"restore");
        else actual.length=0; // the constant-only stage must restore the bounds itself
        UMSR_Stage();
        expect(masks===2*(i+1),"terrain mask lost");
        expect(actual[1]===world,"unaffected seat");
        expect(actual[2]===(observed?box:lastConstant?solo:world),"dynamic after constant");
        expect(actual[3]===(observed?(lastConstant?solo:box):world),"constant after dynamic");
    }
}
