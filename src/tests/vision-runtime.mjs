import assert from "node:assert/strict";
import vm from "node:vm";

export function visionRuntime(src) {
    const table=new Map(),bag=new Map(),placed={id:7},live=new Set();
    const ctx={
        c_dataTypeRevealer:28,
        libA55E0401_gf_GuiGet(k){
            const value=bag.get((k[0]==="B"?"Bool":"Int")+k.slice(1));
            return value==null?"":typeof value==="boolean"?String(+value):String(value);
        },
        DataTableSetRevealer:(shared,k,h)=>{if(shared)table.set(k,h)},
        DataTableGetRevealer:(_,k)=>table.get(k),
        DataTableValueExists:(_,k)=>table.has(k),
        DataTableValueType:(_,k)=>typeof table.get(k)==="number"?1:28,
        DataTableValueRemove:(_,k)=>table.delete(k),
        gv_view:[Array(4).fill(null),Array(4).fill(null)],
        IntToString:String,RegionFromId:i=>i===7?placed:null,RegionEntireMap:()=>({world:true}),
        Point:(x,y)=>({x,y}),PointGetX:p=>p.x,PointGetY:p=>p.y,
        RegionRect:(x,y,a,b)=>({lo:{x,y},hi:{x:a,y:b}}),
        RegionCircle:({x,y},r)=>({lo:{x:x-r,y:y-r},hi:{x:x+r,y:y+r},r}),
        RegionGetBoundsMin:a=>a.lo,RegionGetBoundsMax:a=>a.hi,
        UMS_GetMappedPlayer:i=>i===1?2:i,
        DataTableSetString(_,k,v){ctx[k]=v;},
        VisRevealerLastCreated:()=>ctx.last??null,
        VisRevealerCreate(player,area){const h={player,area,on:true};live.add(h);ctx.last=h;return h;},
        VisRevealerEnable(h,on){assert(live.has(h));h.on=on;},
        VisRevealerDestroy(h){assert(live.delete(h));}
    };
    for(const [type,def] of [["Int",0],["Bool",false],["Point",null],["String",""]]) {
        ctx["UMS_Save"+type]=(key,v)=>bag.set(type+key,v);
        ctx["UMS_Load"+type]=key=>type==="Int" ? Number(bag.get(type+key)??def) : (bag.get(type+key)??def);
    }
    for(const [,size,name] of src.matchAll(/^\w+\[(\d+)\] (\w+);/gm)) ctx[name]=Array(+size).fill(null);
    for(const [,name] of src.matchAll(/^revealer (umsr47\w+);/gm)) ctx[name]=null;
    for(const [,name] of src.matchAll(/^(?:int|bool) (umsr(?:47|50)\w+);/gm)) ctx[name]=0;
    for(const [code] of src.matchAll(/^\w+ UMSR(?:47|50)_\w+\([^\n]*\) \{[^]*?^\}/gm)){
        vm.runInNewContext(code.replace(/^\w+ (\w+)\(([^)]*)\)/,(_,n,p)=>"function "+n+"("+p.replace(/\w+ (\w+)/g,"$1")+")")
            .replace(/^(\s*)(int|fixed|region|point|bool|revealer|string) (\w+)/gm,"$1let $3"),ctx);
    }
    return {ctx,table,bag,placed,live};
}
