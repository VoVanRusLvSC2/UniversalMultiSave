"""Bind a once-only block to the same dispatch and region keys as wait frames."""
from ..frontend.recovery_ast import _query, _parser_input, permanent_triggers
from ..presentation import binding_key
from ..templates import galaxy
from .regions import region_address
import json


def discover_batches(state, sources, candidates):
    kinds = {path:t for path,t,dims in state.rows if not dims}
    arrays = {path[:-4]: int(dims[0][1]) for path, kind, dims in state.rows
              if kind=="region" and path.endswith("[i0]") and len(dims)==1
              and str(dims[0][1]).isdecimal() and 0<int(dims[0][1])<=64}
    if not kinds:
        return
    claimed = set()
    for i in sorted(set(candidates)):
        src = sources[i]
        others = [text for j,text in enumerate(sources) if j!=i]
        for fn,line,ops,rest in json.loads(_query("umsRegionBatches",_parser_input(src),True)):
            guard = next(o[1] for o in ops if o[0]=="clear")
            names = [o[1] for o in ops if o[0]=="create"]
            targets = {o[2] for o in ops if o[0]=="bind"}
            if any(o[1] not in state.private_shapes for o in ops if o[0]=="private"):
                continue
            bases = {n.split("[")[0] for n in names if "[" in n}
            cells = [op[1] for op in ops if op[0] in ("create","vacant") and "[" in op[1]]
            if any(b not in arrays or any(b.split(".")[0] in text for text in others) for b in bases):
                continue
            expected = {f"{b}[{i}]" for b in bases for i in range(arrays[b])}
            if set(cells)!=expected or len(cells)!=len(expected):
                continue
            known = {**kinds, **dict.fromkeys(expected,"region")}
            if (not targets or len(names)>64 or len(ops)>256 or kinds.get(guard)!="bool"
                    or any(known.get(n)!="region" for n in names)
                    or any(kinds.get(t)!="trigger" for t in targets)
                    or set(names).intersection(state.private_shapes)
                    or set(names).intersection(dict(state.startup_regions))
                    or set(targets).intersection(claimed)
                    or any(n in text for text in others for n in [guard.split(".")[0],*targets])):
                continue
            # Prove event ownership on a copy with just the batch removed.
            # Any second listener, writer or escaping trigger invalidates replay.
            closure="\n".join([rest,*others])
            definitions=_query("umsDefinedFunctions", _parser_input(closure))
            reserved={"RegionRect","RegionCircle","RegionAddRegion","Point","TriggerAddEventUnitRegion",
                      "EventUnitRegion","RegionContainsPoint","TriggerCreate","TriggerDestroy"}
            reserved.update({"RegionGetCenter","libNtve_gf_UnitInRegion"})
            if definitions is None or reserved.intersection(json.loads(definitions)):
                continue
            fixed=permanent_triggers(closure,replacement_owners=True)
            if any(not fixed.get(t) or fixed[t][1:]!=[[]] for t in targets):
                continue
            # The AST query returns permanent factories in InitMap execution
            # order. A set or alphabetic sort here would destroy that proof.
            # Registration order is a separate sequence carried by ops.
            handlers={t:record[0] for t,record in fixed.items() if t in targets}
            state.region_batches.append((guard,ops,handlers))
            claimed.update(targets)
            state.startup_regions += tuple((n,"Batch49:"+guard) for n in names)


def emit(plans, action):
    phase={"Save":0,"Prepare":2,"Restore":3}.get(action)
    if phase is None:
        return []
    error="UMS.Block" if phase==0 else "UMS.VerifyError"
    return [f'    if (!UMSB49_IO{i}({phase})) {{ DataTableSetString(true,"{error}","Region batch {i}"); return; }}'
            for i,_ in enumerate(plans,1)]

def _constructor(form, *values):
    if form=="rect":
        return "RegionRect("+",".join(values)+")"
    x,y,r=values
    return f"RegionCircle(Point({x},{y}),{r})"


def render(idx, plan, keys, *, observed=False):
    guard, ops, handlers = plan
    slots = {op[1]:f"umsbArea{i}" for i,op in enumerate(ops) if op[0]=="create"}
    blocks = {name:[] for name in "locals owners live records existing bounds inactive fresh swap clear create publish events".split()}
    def add(block, code):
        blocks[block].append("    "+code)
    staged=[]
    if any(op[0]=="union" for op in ops):
        add("locals","region umsbPart;")
    for i,(name,callback) in enumerate(handlers.items()):
        local=f"umsbNew{i}"
        add("locals",f"trigger {local};")
        add("owners",f'if ({name}==null || TriggerGetFunction({name})!="{callback}") {{ return false; }}')
        add("inactive",f"if (TriggerActiveCount({name})!=0) {{ return false; }}")
        add("fresh",f'{local}=TriggerCreate("{callback}");')
        cleanup=" ".join(f"TriggerDestroy({prev});" for prev in staged)
        add("fresh",f"if ({local}==null) {{ {cleanup} return false; }}")
        add("fresh",f"TriggerEnable({local},false);")
        add("swap",f"TriggerDestroy({name}); {name}={local};")
        staged.append(local)
    for name,local in slots.items():
        add("locals",f"region {local};")
        add("live",f"if (({name}==null)!=absent) {{ return false; }}")
        key=region_address(name)
        add("records",f'    if (wanted) {{ if (UMS_LoadInt("{key}")!=1) {{ return false; }} }} '
                      f'else if (UMS_LoadInt("{key}")!={keys[name]}) {{ return false; }}')
        # Immutable recipe proves shape, readback checks engine placement.
        add("existing",f"{local}={name};")
        blocks["bounds"].append(galaxy("RegionBounds49").replace("@area",local)
                                .replace("@key","RB49"+key))
        add("clear",f"{name}=null;")
        add("publish",f"{name}={local};")
    for op,name,*args in ops:
        if op=="vacant":
            key=region_address(name)
            add("live",f"if ({name}!=null) {{ return false; }}")
            add("records",f'if (UMS_LoadInt("{key}")!=1) {{ return false; }}')
        elif op=="create":
            add("create",f"{slots[name]}={_constructor(*args)}; if ({slots[name]}==null) {{ return false; }}")
        elif op=="union":
            add("create",f"umsbPart={_constructor(*args)}; if (umsbPart==null) {{ return false; }}")
            add("create",f"RegionAddRegion({slots[name]},umsbPart);")
        elif op=="bind":
            trigger,enter=args
            add("events",f"TriggerAddEventUnitRegion({trigger},null,{name},{enter});")
    text=galaxy("RegionBatch49").replace("@guardKey",binding_key(guard,"bool"))
    if observed:
        from .region_observers import bindings, journal
        records, verify, release = journal(idx, bindings(ops), handlers)
        blocks["live"].append(verify)
        blocks["clear"].append(release)
        blocks["events"] = [call+"\n"+record for call,record in zip(blocks["events"], records, strict=True)]
    inverted = ["clear",guard,"inverted"] in ops
    negate = "!" if inverted else ""
    text=text.replace("@negate",negate).replace("@absentBit","0" if inverted else "1")
    text=text.replace("@presentBit","1" if inverted else "0")
    text=text.replace("@guard",guard).replace("@id",str(idx))
    for block,code in blocks.items():
        text=text.replace("@"+block,"\n".join(code))
    return text
