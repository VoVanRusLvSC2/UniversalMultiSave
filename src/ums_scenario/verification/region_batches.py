"""Compare packed region replay to the ordered AST recipe and phase boundaries."""
import json
from ..compiler.region_batches import render
from ..parser.lexer import tokens


def verify_batches(stream, ends, rows, *, packed=False):
    plans = {}
    callbacks = {}
    recipes = {}
    observed = {}
    for row in rows:
        kind, _, rest = row.partition("\t")
        if kind=="RegionOrder50":
            number,guard=rest.split("\t")
            if number in observed:
                raise ValueError("Duplicate observed region batch")
            observed[number]=guard
        elif kind=="RegionBatch49":
            ops=json.loads(rest.split("\t",2)[2])
            guard=next(o[1] for o in ops if o[0]=="clear")
            recipes.setdefault(guard,[]).append(ops)
        elif kind=="RegionReplay49":
            number,guard,count=rest.split("\t")
            if number in plans:
                raise ValueError("Duplicate region replay")
            plans[number]=(guard,int(count))
        elif kind=="RegionHandler49":
            number,key,callback=rest.split("\t")
            group=callbacks.setdefault(number,{})
            if key in group:
                raise ValueError("Duplicate region handler")
            group[key]=callback
    phases=("UMS_AutoSave","UMS_AutoCheckFields","UMS_AutoPrepareFields","UMS_AutoRestore")
    functions=set(phases)|{"UMSB49_IO"+n for n in plans}|{"UMSF47_FindPlaced","UMSF47_RegionValue","UMSF47_ValidRegion"}
    words=[t.text for t in stream]
    bodies={}
    for i,word in enumerate(words[:-3]):
        if word not in functions or words[i-1] not in ("void","bool","int","region") or words[i+1]!="(":
            continue
        start=ends[i+1]+1
        if words[start]!="{":
            continue
        if word in bodies:
            raise ValueError("Duplicate region transfer function "+word)
        bodies[word]=words[start+1:ends[start]]
    if bodies.keys()!=functions or plans.keys()!=callbacks.keys():
        raise ValueError("Missing region replay functions or handlers")
    if any(n not in plans or plans[n][0]!=guard for n,guard in observed.items()):
        raise ValueError("Unexpected observed region batch")
    keys={}
    table=bodies["UMSF47_FindPlaced"]
    for i,word in enumerate(table):
        if word=="area" and table[i+1]=="==":
            stop=table.index(")",i)
            if table[stop+1:stop+3]==["{","return"]:
                keys["".join(table[i+2:stop])]=int(table[stop+3])
    from ..compiler.regions import region_address
    decoded = "".join(bodies["UMSF47_RegionValue"])
    valid = "".join(bodies["UMSF47_ValidRegion"])
    if len(set(keys.values()))!=len(keys):
        raise ValueError("Duplicate shared region identity")
    for number,(guard,count) in plans.items():
        name="UMSB49_IO"+number
        handlers=callbacks[number]
        if len(handlers)!=count or len(recipes.get(guard,()))!=1:
            raise ValueError("Incomplete shared region batch "+guard)
        ops=recipes[guard][0]
        if {op[2] for op in ops if op[0]=="bind"}!=handlers.keys():
            raise ValueError("Incorrect shared region listeners")
        if any(o[1] not in keys for o in ops if o[0]=="create"):
            raise ValueError("Missing shared region identity")
        # Match the entire range, including trailing empty cells, against
        # both real field loops. A truncated recipe alone cannot prove size.
        from ..presentation import binding_key
        arrays={area.split("[")[0] for op,area,*_ in ops if op=="create" and "[" in area}
        for base in arrays:
            size=sum(op in ("create","vacant") and area.startswith(base+"[") for op,area,*_ in ops)
            field=base+"[i0]"
            prefix=binding_key(field,"region")
            head=f'i0=0;while(i0<{size}){{k="{prefix}"+"_"+IntToString(i0);'
            transfers={"UMS_AutoSave":f"UMS47_regionSave(k,{field});",
                       "UMS_AutoRestore":f"{field}=UMS47_regionLoad(k,{field});"}
            for phase,transfer in transfers.items():
                if "".join(bodies[phase]).count(head+transfer+"i0+=1;}")!=1:
                    raise ValueError("Incomplete shared region transfer "+field)
        for op,area,*_ in ops:
            if op!="create":
                continue
            branch=f"if(key=={keys[area]})"
            address=region_address(area)
            if (decoded.count(branch)!=1 or branch+"{return"+area+";}" not in decoded or
                    valid.count(branch)!=1 or branch+'{returnUMS_LoadInt("'+address+'")==key;}' not in valid):
                raise ValueError("Incorrect shared region lookup "+area)
        expected=render(number,(guard,ops,handlers),keys,observed=number in observed)
        template=[t.text for t in tokens(expected)]
        # Final observer instrumentation rewrites both native calls. Require
        # the entire packed sequence so a missing hook cannot pass as raw.
        if packed:
            hooked={"TriggerAddEventUnitRegion","TriggerDestroy"}
            template=["UMSX_"+w if w in hooked else w for w in template]
        if bodies[name]!=template[template.index("{")+1:-1]:
            raise ValueError("Altered shared region replay "+guard)
        for phase,owner in enumerate(phases):
            body=bodies[owner]
            if body.count(name)!=1 or body[body.index(name)+1:body.index(name)+4]!=["(",str(phase),")"]:
                raise ValueError("Incorrect shared region phase "+owner)


def expand_region_claims(rows, claims):
    """Expand a reported loop family from its active AST replay contract."""
    arrays={p[:-4] for p in claims if p.endswith("[i0]")}
    if not arrays:
        return claims
    guards={r.split("\t")[2] for r in rows if r.startswith("RegionReplay49\t")}
    cells={name:{} for name in arrays}
    for line in rows:
        if not line.startswith("RegionBatch49\t"):
            continue
        ops=json.loads(line.split("\t",3)[3])
        if not any(op=="clear" and name in guards for op,name,*_ in ops):
            continue
        for op,name,*_ in ops:
            base,sep,tail=name.partition("[")
            if op not in ("create","vacant") or not sep or base not in arrays:
                continue
            index=tail[:-1]
            if (not tail.endswith("]") or not index.isdecimal() or str(int(index))!=index
                    or int(index) in cells[base]):
                raise ValueError("Invalid shared region cell "+name)
            cells[base][int(index)]=op
    result=[p for p in claims if not p.endswith("[i0]")]
    for base,slots in sorted(cells.items()):
        if ("create" not in slots.values() or set(slots)!=set(range(len(slots)))
                or len(slots)>64 or claims.count(base+"[i0]")!=1):
            raise ValueError("Incomplete shared region array "+base)
        result.extend(f"{base}[{i}]" for i,op in slots.items() if op=="create")
    return result


def verify_observers(sources, rows):
    """Match both the transformed author block and replay, across includes."""
    from ..compiler.region_observers import EVENT, bindings, journal
    from .archive_scripts import component_tokens

    plans = {n: guard for line in rows if line.startswith("RegionOrder50\t")
             for _,n,guard in [line.split("\t")]}
    if not plans:
        return 0
    recipes = {}
    for line in rows:
        if line.startswith("RegionBatch49\t"):
            ops = json.loads(line.split("\t", 3)[-1])
            guard = next(op[1] for op in ops if op[0]=="clear")
            recipes[guard] = bindings(ops)
    expected, owners = {}, {}
    for number,guard in plans.items():
        entries = recipes[guard]
        records, _, _ = journal(number, entries)
        expected[number] = []
        for (handler, area, direction), record in zip(entries, records, strict=True):
            if owners.setdefault(handler, number) != number:
                raise ValueError("Shared event handler across region batches")
            call = f"UMSX_{EVENT}({handler},null,{area},{direction});"
            expected[number].append(tuple(t.text for t in tokens(call+record)))

    copies = dict.fromkeys(plans, 0)
    for source in sources:
        if EVENT not in source:
            continue
        stream = component_tokens(sources, source)
        progress = dict.fromkeys(plans, 0)
        for i, t in enumerate(stream):
            if t.text not in (EVENT,"UMSX_"+EVENT) or i+2>=len(stream):
                continue
            number = owners.get(stream[i+2].text)
            if not number:
                continue
            pattern = expected[number][progress[number]]
            if tuple(v.text for v in stream[i:i+len(pattern)]) != pattern:
                raise ValueError("Incorrect region observation order for "+plans[number])
            progress[number] += 1
            if progress[number]==len(expected[number]):
                progress[number] = 0
                copies[number] += 1
        if any(progress.values()):
            raise ValueError("Incomplete observed subscription block")
    if any(n!=2 for n in copies.values()):
        raise ValueError("Missing or repeated foreground region registration")
    return sum(map(len,expected.values()))
