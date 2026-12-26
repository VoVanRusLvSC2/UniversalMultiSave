"""Compare packed region replay to the ordered AST recipe and phase boundaries."""
import json
from ..compiler.region_batches import render
from ..parser.lexer import tokens


def verify_batches(stream, ends, rows, *, packed=False):
    plans = {}
    callbacks = {}
    recipes = {}
    for row in rows:
        kind, _, rest = row.partition("\t")
        if kind=="RegionBatch49":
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
        for op,area,*_ in ops:
            if op!="create":
                continue
            branch=f"if(key=={keys[area]})"
            address=region_address(area)
            if (decoded.count(branch)!=1 or branch+"{return"+area+";}" not in decoded or
                    valid.count(branch)!=1 or branch+'{returnUMS_LoadInt("'+address+'")==key;}' not in valid):
                raise ValueError("Incorrect shared region lookup "+area)
        expected=render(number,(guard,ops,handlers),keys)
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
