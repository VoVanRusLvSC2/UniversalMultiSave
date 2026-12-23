// Exercise the real Galaxy traversal using ordered, unique engine group doubles.
import fs from "node:fs";
import assert from "node:assert/strict";
import vm from "node:vm";

const world=fs.readFileSync("mod/World.galaxy","utf8");
const ctx={ums_indexTag:[],ums_size:0,ums_serial:0,ums_objects:[],ums_parent:[],ums_bag:[],ums_overflow:false,
    ums_error:"",ums_num:String, c_unitStateInsideTransport:"inside",c_unitStateIsTransport:"transport",
    c_timeReal:1,c_unitCountAll:0,Wait(){},ums_world:()=>ctx.all.slice(),
    UnitGroupEmpty:()=>[],UnitGroupCount:g=>g.length,UnitGroupUnit:(g,i)=>g[i-1],
    UnitGroupHasUnit:(g,u)=>g.includes(u),UnitGroupAdd(g,u){if(!g.includes(u))g.push(u);},
    UnitGroupAddUnitGroup(g,x){for(const u of x)ctx.UnitGroupAdd(g,u);},
    UnitIsValid:u=>!!u,UnitIsAlive:u=>!u.dead,UnitTransport:u=>u.carrier,
    UnitGetMagazine:()=>null,UnitInventoryGroup:u=>u.items,UnitCargoGroup:u=>u.passengers,
    UnitTestState:(u,k)=>!!u[k],UnitGetType:u=>u.id,UnitGetTag:u=>u.id,
    DataTableValueRemove:(_,k)=>ctx.table.delete(k),DataTableSetInt:(_,k,i)=>ctx.table.set(k,i),
    ums_uid:u=>ctx.table.get("UMS"+ctx.ums_serial+"_"+u.id)||0,ums_ref:i=>ctx.ums_objects[i]};
for(const name of ["ums_append","ums_appendGroup","ums_discoverContents","ums_containmentIndex","ums_checkContents","ums_index","ums_membersMatch","ums_indexMatches","ums_unindex"]){
    const src=world.match(new RegExp("^(void|bool) "+name+"\\([^]*?^\\}","m"))[0]
        .replace(/^(void|bool) /,"function ").replace(/\b(unitgroup|unit|int|string|bool) (?=\w+[,)]|\w+, )/g,"")
        .replace(/^(\s*)(unitgroup|unit|int|string) /gm,"$1let ");
    vm.runInNewContext(src,ctx);
}
function index(...all){ctx.all=all;ctx.table=new Map();ctx.ums_error="";return ctx.ums_index();}
const bag={id:"bag"},item={id:"item"},ship={id:"ship",transport:true};
const passenger={id:"pilot",inside:true,carrier:ship,items:[bag]};
ship.passengers=[passenger];bag.items=[item];
for(let i=0;i<100;i++){
    assert(index(...(i%2?[item,ship]:[item,bag,passenger])));
    assert.equal(ctx.ums_size,4);
    assert.deepEqual(ctx.ums_objects.slice(1,5),[ship,passenger,bag,item]);
    assert.deepEqual(ctx.ums_parent.slice(1,5),[0,1,0,0]);
    assert.deepEqual(ctx.ums_bag.slice(1,5),[0,0,2,3]);
}
ship.passengers=[];
assert(!index(passenger,ship));assert.match(ctx.ums_error,/Missing container/);
ship.passengers=[passenger];passenger.carrier=null;
assert(!index(ship));assert.match(ctx.ums_error,/Changed transport/);
assert(index(...Array.from({length:9000},(_,i)=>({id:i}))));
assert.equal(ctx.ums_size,9000);
console.log("PASS hidden passenger inventories and nested containers x100, orphan rejection, 9000 roots");

const host={id:"launcher",items:[item]};
const drone={id:"drone",launcher:host};
const saved=new Map();
Object.assign(ctx,{
    UnitGetMagazine:u=>u.launcher??null,UnitOrderCount:()=>0,UnitGetOwner:()=>1,
    ums_payloadAction:()=>"",ums_payloadMove:()=>"",ums_attackReference:()=>0,
    ums_put:(k,v)=>saved.set(k,v)
});
for(let i=0;i<100;i++){
    saved.clear();
    assert(index(...(i%2?[drone,host]:[drone])));
    assert.equal(ctx.ums_size,2);
    assert.deepEqual(ctx.ums_objects.slice(1,3),[host,item]);
    assert.equal(saved.get("magFlight1"),"1 drone_1_idle 0");
    assert.equal(saved.get("magSchema"),"1");
    assert.equal(saved.get("magFlights"),"1");
}
const old=[drone];
ctx.ums_containmentIndex(old,[]);
assert.deepEqual(old,[drone,host]);
host.launcher=drone;
assert(!index(drone));
assert.match(ctx.ums_error,/Missing launcher/);
console.log("PASS hidden launcher discovered once during capture and cleanup, cyclic launcher rejected");

passenger.carrier=ship;
for(let i=0;i<100;i++){
    assert(index(ship));
    for(let k=1;k<=4;k++)assert(ctx.ums_indexMatches(k));
    bag.items=[];
    assert(!ctx.ums_indexMatches(4));
    assert.match(ctx.ums_error,/Inventory changed/);
    bag.items=[item];
    passenger.carrier=null;
    assert(!ctx.ums_indexMatches(2));
    passenger.carrier=ship;
    ship.inside=true;
    assert(!ctx.ums_indexMatches(1));
    ship.inside=false;
    item.id="recycled";
    assert(!ctx.ums_indexMatches(4));
    const readTag=ctx.UnitGetTag;
    ctx.UnitGetTag=()=>assert.fail("queried tag after object removal");
    item.dead=true;
    assert(!ctx.ums_indexMatches(4));
    ctx.ums_unindex();
    assert.equal(ctx.table.size,0);
    ctx.UnitGetTag=readTag;
    item.dead=false;
    item.id="item";
}
console.log("PASS stale inventories, transports and recycled tags rejected before writes, index cleanup x100");

const loose={id:"loose"};
for(let i=0;i<100;i++){
    assert(index(ship,loose));
    bag.items.push(loose);
    assert(!ctx.ums_indexMatches(4)); // formerly a root
    bag.items.pop();
    ship.passengers.push({id:"unindexed"});
    assert(!ctx.ums_indexMatches(1));
    ship.passengers.pop();
    loose.launcher=ship;
    assert(!ctx.ums_indexMatches(2));
    loose.launcher=null;
    ship.items=[{id:item.id}];
    assert(!ctx.ums_indexMatches(1)); // same tag, different instance
    ship.items=[];
    for(let k=1;k<=5;k++)assert(ctx.ums_indexMatches(k));
    ctx.ums_unindex();
}
console.log("PASS owner-side inventory, cargo and magazine drift including previously separate world roots x100");

// A removed unit must not reach engine-only getters after a scheduling break.
const originalMagazine=ctx.UnitGetMagazine;
const batch=Array.from({length:256},(_,i)=>({id:"root"+i}));
let ticks=0;
ctx.Wait=()=>{if(++ticks===2)batch[255].dead=true;};
ctx.UnitGetMagazine=u=>{assert(!u.dead);return originalMagazine(u)};
assert(!index(...batch));
assert.match(ctx.ums_error,/World unit changed/);
ctx.ums_unindex();
assert.equal(ctx.table.size,0);
ctx.Wait=()=>{};
ctx.UnitGetMagazine=originalMagazine;
assert(index(ship));
const originalRef=ctx.ums_ref;
ctx.ums_ref=i=>i===4?{id:item.id}:originalRef(i);
assert(!ctx.ums_indexMatches(3));
ctx.ums_ref=originalRef;
ctx.ums_unindex();
console.log("PASS stale unit after indexing yield and equal-tag item substitution rejected");

// The second container read may occur after a real-time yield. A removed
// child can still occupy a slot in the discovery group.
const inventory=ctx.UnitInventoryGroup;
for(let turn=0;turn<100;turn++){
    let reads=0;
    ctx.UnitInventoryGroup=u=>{
        if(u===bag && ++reads===2){
            item.dead=true;
            return [];
        }
        return inventory(u);
    };
    assert(!index(ship),"disappeared inventory item accepted");
    assert.match(ctx.ums_error,/Nested unit changed/);
    ctx.ums_unindex();
    item.dead=false;
    ctx.UnitInventoryGroup=inventory;
    assert(index(ship));
    const nested=[item];
    assert(ctx.ums_checkContents(nested));
    assert(!ctx.ums_checkContents([{id:item.id}]),"reused tag accepted");
    const discover=ctx.ums_containmentIndex;
    let discovered;
    ctx.ums_containmentIndex=(all,g)=>{discover(all,g);discovered=g;};
    ctx.Wait=()=>discovered?.pop();
    assert(!index(ship,...batch.slice(0,255)));
    assert.match(ctx.ums_error,/before membership check/);
    ctx.ums_containmentIndex=discover;
    const large=Array(256).fill(item);
    ctx.Wait=()=>large.shift();
    assert(!ctx.ums_checkContents(large),"shrinking discovery group accepted");
    ctx.Wait=()=>{};
}
console.log("PASS removed, replaced and disappearing nested members across index yields x100");
