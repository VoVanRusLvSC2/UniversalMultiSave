"""Record the actual order of deterministic decorative batches in editable includes."""
import hashlib
import json

from ..frontend.recovery_ast import _parser_input, _worker_parser
from ..templates import galaxy
from ..source import shape


def observe_batches(files, runtime, code, scripts, lifecycle):
    grids = {path.split("[")[0]: loops for path, kind, loops in scripts.rows
             if kind == "actor" and len(loops)==2 and "." not in path}
    owners = {}
    if not grids:
        return runtime, owners
    for path, source in files.items():
        if "libNtve_gf_CreateActorAtPoint" not in source or not any(g in source for g in grids):
            continue
        vm, _ = _worker_parser()
        parsed = _parser_input(source)
        data = vm.get("umsActorBatches")(parsed)
        if not data:
            continue
        info = json.loads(data)
        field, count, batches = info["field"], info["count"], info["batches"]
        if field not in grids or len(batches)>256:
            continue
        others = [code, runtime, *(s for p,s in files.items() if p!=path)]
        if any(field in s or info["storeName"] in s for s in others):
            continue
        zones, width = (int(n) for _,n in grids[field])
        if not any(t=="int" and shape(key)==count+"[]" and len(loops)==1 and int(loops[0][1])==zones
                   for key,t,loops in scripts.rows):
            continue
        if any(z>=zones or n>width for _,z,n,_ in batches):
            continue
        name="umsB47_"+hashlib.sha256(source.encode()).hexdigest()[:14]
        checks, calls, edits = [], [], []
        for i,(fn,z,n,end) in enumerate(batches,1):
            checks.append(f"    if (zone=={z} && recipe=={i}) {{ return {n}; }}")
            calls.append(f"    if (recipe=={i}) {{ {fn}(); return; }}")
            # Recovery spans are UTF-16 offsets. The source can include astral characters.
            pos = len(parsed.encode("utf-16-le")[:2*end].decode("utf-16-le"))
            if source[pos:pos+1]!="}":
                raise ValueError("Invalid decoration batch span")
            edits.append((pos,f"    {name}Recipe[{z}][{count}[{z}]-{n}]={i};\n"))
        for pos,edit in sorted(edits,reverse=True):
            source=source[:pos]+edit+source[pos:]
        files[path]=f"int[{zones}][{width}] {name}Recipe;\n"+source
        module=galaxy("ActorBatches")
        for token,value in dict(zones=zones,width=width,name=name,field=field,count=count,
                                size="\n".join(checks),create="\n".join(calls)).items():
            module=module.replace("@"+token,str(value))
        runtime+="\n"+module
        lifecycle.before_load.append(name+"Prepare();")
        lifecycle.capture.append(name+"IO(true);")
        lifecycle.restore.append(name+"IO(false);")
        owners[field+"[][]"]="Literal actor batch order and counts. Animation phase estimated."
    return runtime, owners
