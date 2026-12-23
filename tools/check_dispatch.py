"""Exercise only canonical UMS dispatch codecs matched in a packed local map."""
import argparse
import json
from math import prod
from pathlib import Path
import re
import sys
import tempfile

import quickjs

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"src"))
from map_io.archive import stage_map
from ums_scenario.compiler.dispatch import emit
from ums_scenario.presentation import binding_key


def check(script,row):
    _,kind,field,details=row.split("\t")
    base, dot, member=field.partition(".")
    root=base.split("[")[0]
    if dot and (not re.fullmatch(r"[a-zA-Z_]\w*",member) or member=="__proto__"):
        raise ValueError("Malformed dispatch member")
    if kind!="trigger" or not re.fullmatch(r"[a-zA-Z_]\w*",root):
        raise ValueError("Malformed dispatch declaration")
    key=binding_key(root+dot+member,"dispatch")
    name="UMSD_"+key
    start=script.index("int "+name+"Encode(")
    end=script.index("\n}",script.index("bool "+name+"(",start))+2
    fragment=script[start:end]
    local=re.search(r"bool "+name+r"\(int (\w+)Phase\)",fragment)[1]
    names=re.findall(r"if \("+local+r"Value==(\w+)\)",fragment)
    line=next(l for l in fragment.splitlines() if local+"Target="+root+"[" in l or local+"Target="+root+";" in l)
    dims=tuple(map(int,re.findall(r"%(\d+)\]",line)))
    size=prod(dims)
    if (size<=0 or size>100000 or len(names)!=len(set(names))
            or not details.startswith(f"{size} slots, {len(names)} AST targets,")
            or field!=root+"".join(f"[i{i}]" for i in range(len(dims)))+dot+member):
        raise ValueError("Table shape or target count mismatch")
    # Execute only a freshly generated canonical function after byte comparison.
    canonical=emit((root+dot+member,dims,names))
    if canonical[canonical.index("int "+name+"Encode("):].strip()!=fragment:
        raise ValueError("Packed codec differs from the verified emitter")
    js=re.sub(r"^(?:trigger|int|bool) ","function ",canonical,flags=re.M)
    js=re.sub(r"\((?:int|trigger) ","(",js)
    js=re.sub(r"^    (?:int|string|trigger) ","    let ",js,flags=re.M)
    js=re.sub(local+r"Pos/(\d+)",lambda m:f"Math.floor({local}Pos/{m[1]})",js)
    vm=quickjs.Context()
    vm.set_time_limit(90)
    vm.set_memory_limit(64*1024*1024)
    vm.eval(js)
    vm.eval(r"""
    (function(root,names,dims,member,codec,key) {
        const bank=new Map();
        const build=([n,...rest])=>Array.from({length:n},()=>rest.length?build(rest):null);
        const array=globalThis[root]=dims.length?build(dims):null;
        globalThis.IntToString=String;
        globalThis.Wait=()=>{};
        globalThis.c_timeReal=1;
        globalThis.UMS_SaveInt=(k,v)=>bank.set(k,v);
        globalThis.UMS_LoadInt=k=>bank.get(k)??0;
        const cells=[];
        function gather(a){
            a.forEach((v,i)=>Array.isArray(v)?gather(v):cells.push([a,i]));
        }
        if(dims.length)gather(array);else cells.push([globalThis,root]);
        if(member)for(const slot of cells){
            const record=slot[0][slot[1]]={[member]:null};
            slot[0]=record;
            slot[1]=member;
        }
        const used=new Set();
        let serial=0;
        for(let pass=0;pass<100;pass++){
            bank.clear();
            for(const n of names)globalThis[n]={};
            let expected=[];
            cells.forEach(([a,i],j)=>{
                const k=(j+pass)%7===0?null:names[serial++%names.length];
                a[i]=k?globalThis[k]:null;
                if(k)used.add(k);
                expected.push(k);
            });
            if(!codec(0))throw Error("capture");
            for(const n of names)globalThis[n]={};
            for(const [a,i] of cells)a[i]={};
            if(!codec(1)||!codec(2))throw Error("load");
            cells.forEach(([a,i],j)=>{
                if(a[i]!== (expected[j]?globalThis[expected[j]]:null))throw Error("identity");
            });
            bank.delete(key+"M0");
            if(codec(1))throw Error("missing presence accepted");
        }
        if(used.size!==names.length)throw Error("incomplete target coverage");
    })
    """+"("+json.dumps(root)+","+json.dumps(names)+","+json.dumps(dims)+","+json.dumps(member)+","+name+","+json.dumps(key)+")")
    return dict(slots=size,targets=len(names),cycles=100)


def inspect(archive,report):
    rows=[line for line in report.read_text("utf-8-sig").splitlines() if line.startswith("DispatchArray\t")]
    if not rows:
        return []
    with tempfile.TemporaryDirectory() as work:
        root=Path(work)/"components"
        stage_map(archive,root)
        script=(root/"MapScript.galaxy").read_text("utf-8-sig")
        return [check(script,row) for row in rows]


if __name__=="__main__":
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument("archive",type=Path)
    cli.add_argument("report",type=Path)
    args=cli.parse_args()
    print(json.dumps(inspect(args.archive,args.report)))
