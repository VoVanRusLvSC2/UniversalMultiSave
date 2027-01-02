"""Match each child payload to its own window and pre-mutation check."""
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def verify_child_presence(stream, ends, rows):
    expected = {r.split("\t")[2] for r in rows if r.startswith("ChildRebind\tControl\t")}
    absolute = {r.split("\t")[2] for r in rows if r.startswith("AbsoluteLayout47\tControl\t")}
    links = {}
    for row in rows:
        if not row.startswith("ChildPresence48\t"):
            continue
        _, kind, child, parent = row.split("\t")
        if kind != "Control" or child in links or not parent:
            raise ValueError(f"Invalid child presence inventory for {child}")
        links[child] = parent
    if links.keys() != expected:
        raise ValueError("Child presence inventory does not match constructor bindings")

    if not expected:
        return
    permanent = {}
    for row in rows:
        if not row.startswith("StaticChild50\t"):
            continue
        _, kind, child, parent, native, width, height = row.split("\t")
        if child not in links:
            continue
        if (kind!="Control" or links[child]!=parent or child in permanent or
                not native.startswith("c_triggerControlType") or not native.isidentifier() or
                any(not x.isdecimal() or int(x)<1 for x in (width,height))):
            raise ValueError(f"Invalid permanent child inventory for {child}")
        permanent[child]=f"{child},{native},{width},{height}"
    if permanent:
        source = galaxy("StaticChild50")
        variants = [source]
        if any(t.text=="UMSX_TableKey" for t in stream):
            variants.append(source.replace("DataTableSetString(true,error,",
                                           "DataTableSetString(true,UMSX_TableKey(error),"))
        starts = [i-1 for i,t in enumerate(stream) if i and t.text=="UMSF50_StaticChild"
                  and stream[i-1].text=="bool"]
        if len(starts)!=1 or not any(tuple(x.text for x in stream[starts[0]:starts[0]+len(body)])==body
                                    for body in (tuple(t.text for t in tokens(v)) for v in variants)):
            raise ValueError("Missing or modified permanent child validator")
    parents = set(links.values())
    startup = {}
    for row in rows:
        if row.startswith("StartupPresence50\tDialog\t"):
            _, _, field, state = row.split("\t", 3)
            if field not in parents:
                continue
            if field in startup or state not in ("true", "false"):
                raise ValueError(f"Invalid startup occupancy for {field}")
            startup[field] = state
    helper = tuple(t.text for t in tokens(galaxy("ChildPresence48")))
    matches = 0
    functions = {}
    for i, t in enumerate(stream[:-1]):
        if t.text=="UMSF48_CheckChildRecord" and i and stream[i-1].text=="bool":
            if tuple(x.text for x in stream[i-1:i-1+len(helper)]) == helper:
                matches += 1
        if t.text not in ("UMS_AutoSave", "UMS_AutoCheckFields", "UMSX_Prepare",
                          "UMSF95_Layers", "UMSF95_Head") or stream[i+1].text != "(":
            continue
        start = ends[i+1]+1
        if stream[start].text == "{":
            if t.text in functions:
                raise ValueError(f"Duplicate child presence phase {t.text}")
            functions[t.text] = [part.text for part in stream[start+1:ends[start]]]
    if matches != 1:
        raise ValueError("Missing or modified child presence validator")
    save = functions.get("UMS_AutoSave", [])
    if not save or save[0] != "string":
        raise ValueError("Missing child capture body")
    k = save[1]
    capture = "".join(save)
    check = "".join(functions.get("UMS_AutoCheckFields", []))
    prepare = functions.get("UMSX_Prepare", [])
    if not prepare or prepare[0] != "string":
        raise ValueError("Missing child layout readback")
    post = "".join(prepare).partition("UMSX_EndLayout();")[2]
    local = prepare[1]
    layers = "".join(functions.get("UMSF95_Layers", []))
    if layers:
        # A layered window saves Live from the latest published rank.
        # Check the complete validator and both callers, including the
        # rank-to-field binding verified by the packed menu proof.
        head = galaxy("LayerHistory95").split("bool UMSF95_Head(", 1)[1].split("void UMSF95_Free(", 1)[0]
        body = head[head.index("{")+1:head.rindex("}")]
        if (functions.get("UMSF95_Head") != [t.text for t in tokens(body)]
                or capture.count("if(!UMSF95_Layers(0)){return;}") != 1
                or check.count("if(!UMSF95_Layers(1)){returnfalse;}") != 1):
            raise ValueError("Invalid layered child presence check")
    for child, parent in links.items():
        key = binding_key(child, "Control")
        owner = binding_key(parent, "Dialog")
        guard = f'{k}="{key}";'
        if child in permanent:
            args = permanent[child]
            guard += (f'if(!UMSF50_StaticChild({k},{args},0)){{return;}}'
                      f'DataTableSetBool(true,"UMS.absoluteMenu."+IntToString({child}),true);')
            for phase, code, var in [(1,check,k),(2,post,local)]:
                call=f'{var}="{key}";if(!UMSF50_StaticChild({var},{args},{phase})){{returnfalse;}}'
                if code.count(call)!=1:
                    raise ValueError(f"Missing permanent child phase {phase} for {child}")
        guard += (f'if({child}>0&&({parent}<=0||DialogControlGetDialog({child})!={parent}))'
                 f'{{DataTableSetString(true,"UMS.Block","Control parent mismatch "+{k});return;}}'
                 f'if({child}>0){{UMS_SaveInt({k}+"Child",2);}}else{{UMS_SaveInt({k}+"Child",1);}}')
        presence = f'{k}="{owner}";'
        if parent in startup:
            presence += f'if(!UMSF50_StartupPresence({k},{parent},{startup[parent]})){{return;}}'
        presence += f'UMS_SaveBool({k}+"Live",{parent}>0);'
        gate = f'if(!UMSF48_CheckChildRecord("{key}","{owner}")){{returnfalse;}}'
        readback = (f'UMSX_CheckStockLayout47({local},{child},true);' if child in absolute
                    else f'UMSX_CheckStock47({local},{child});')
        final = (f'{local}="{key}";if(!UMSF48_CheckChildBinding({local},{child},{parent}))'
                 f'{{returnfalse;}}{readback}')
        if post.count(final)!=1:
            raise ValueError(f"Missing final child binding check for {child}")
        saved = capture.count(presence)
        if parent not in startup and layers.count(f'if(phase==3){{{parent}=UMSF95_Current("{owner}");}}') == 1:
            saved += layers.count(f'if(!UMSF95_Head("{owner}",phase,n)){{returnfalse;}}')
        if capture.count(guard)!=1 or saved!=1 or check.count(gate)!=1:
            raise ValueError(f"Incomplete child presence binding for {child} under {parent}")
