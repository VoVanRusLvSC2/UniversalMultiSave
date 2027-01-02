// Exercise the real exclusion journal independently of worker extraction.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import vm from "node:vm";

const body=readFileSync(new URL("../ums_scenario/galaxy/RegionCuts52.galaxy",import.meta.url),"utf8")
    .replaceAll("@key","Case").replaceAll("@id","7").replaceAll("@radius","2.0")
    .replace(/^(\w+) (\w+)\(([^)]*)\) \{/gm,(_,ty,name,args)=>
        "function "+name+"("+args.replace(/\w+ (\w+)/g,"$1")+") {")
    .replace(/^point\[512\] (\w+);/m,"let $1=Array(512).fill(null);")
    .replace(/^(\s*)(region|point|int|bool) (\w+);$/gm,(_,ws,ty,name)=>
        ws+"let "+name+"="+({int:"0",bool:"false"}[ty]??"null")+";")
    .replace(/^(\s*)(int|region|point) /gm,"$1let ");
const base=[], db=new Map();
const ctx=vm.createContext({
    RegionFromId:id=>id===7?base:null, RegionEmpty:()=>[],
    RegionAddRegion:(a,b)=>a.push(...b),
    RegionAddCircle:(a,positive,p,r)=>a.push({x:p.x,y:p.y,r}),
    RegionContainsPoint:(a,p)=>!a.some(c=>Math.hypot(p.x-c.x,p.y-c.y)<=c.r),
    Point:(x,y)=>({x,y}),PointGetX:p=>p.x,PointGetY:p=>p.y,
    IntToString:String,DataTableSetString:(_,k,v)=>db.set(k,v),
    libA55E0401_gf_GuiGet:k=>String(db.get(k)??"")
});
for(const [kind,zero] of [["Point",null],["String",""],["Int",0]]){
    const tag=kind[0];
    ctx["UMS_Save"+kind]=(k,v)=>db.set(tag+k,v);
    ctx["UMS_Load"+kind]=k=>db.get(tag+k)??zero;
}
vm.runInContext(body,ctx);
const current=()=>ctx.UMSF52_GetCase(7);
const cut=(x)=>ctx.UMSF52_CutCase(current(),false,{x,y:1},2);
const save=k=>ctx.UMSF52_CutsSaveCase(k,current());
const load=k=>ctx.UMSF52_CutsLoadCase(k,current());
ctx.UMSF52_CutsSaveCase("absent",null);
save("empty");
const p={x:3,y:1};
ctx.UMSF52_CutCase(current(),false,p,2);
p.x=99;
save("one");
cut(15);
save("two");
for(let run=0;run<100;run++){
    for(const [k,n] of [["one",1],["empty",0],["two",2]]){
        const prior=current();
        assert.equal(load(k),current());
        assert.notEqual(current(),prior);
        assert.equal(current().length,n);
        assert.equal(ctx.RegionContainsPoint(current(),{x:3,y:1}),n===0);
        assert.equal(ctx.RegionContainsPoint(current(),{x:15,y:1}),n<2);
        assert.equal(base.length,0);
        assert(!db.has("UMS.Block"));
    }
    assert.equal(load("absent"),null);
    assert.equal(current().length,0);
}
load("one");
for(const [key,value] of [["Itwo",515],["ItwoBase",8],["StwoRadius","4.0"],["PtwoCut0",null],["Itwo",3]]){
    const old=db.get(key),prior=current();
    db.set(key,value);
    assert.equal(ctx.UMSF52_CutsValidCase("two"),false);
    assert.equal(load("two"),prior);
    assert.match(db.get("UMS.Block"),/Invalid region cuts/);
    db.delete("UMS.Block");
    db.set(key,old);
}
for(let i=0;i<512;i++)cut(i);
save("overflow");
assert.match(db.get("UMS.Block"),/cut limit/);
assert(!db.has("Ioverflow"));
console.log("PASS 100 circular exclusion rollbacks, alias identity, empty, absent, malformed and overflowing journals");
