"""Cross-check a zero-tick UI handoff against the worker and its replay factory."""


def _native(maker):
    if maker == "DialogControlCreate":
        return "c_triggerControlTypeImage"
    return "c_triggerControlType"+maker.removeprefix("libNtve_gf_CreateDialogItem")


def staged_children(facts, children, staged, triggers, uses, kinds):
    frames = getattr(staged, "frames", {})
    routes = {}
    if not frames or not triggers:
        return routes
    for fn, parent, (path, makers, writes, events, escapes, baseline) in facts.get("stagedControls", ()):
        if (path not in children or children[path][0]!=parent or path in uses or path in kinds
                or len(makers)!=1 or escapes or makers[0] not in {
                    "libNtve_gf_CreateDialogItemLabel", "libNtve_gf_CreateDialogItemButton", "DialogControlCreate"}):
            continue
        matches = [(owner, trigger, steps[i]) for owner,(trigger,edges) in staged.items()
                   for steps,_ in [frames.get(owner,((),{}))]
                   for i,edge in enumerate(edges) if edge==(path,True) and i<len(steps)]
        if len(matches)!=1:
            continue
        owner, trigger, step = matches[0]
        if triggers.get(trigger)!=fn:
            continue
        native = _native(makers[0])
        kinds[path] = {native}
        uses[path] = makers, writes, events, escapes, baseline
        routes[path] = (parent, trigger, str(owner), str(step), makers[0])
    return routes


def _projected_operands(stage, worker, maker, parent, step):
    """Expand only frame slots actually saved at this allocation's park."""
    def arguments(items):
        for i,word in enumerate(items):
            if word=="UMSX_"+maker and items[i+1:i+4]==["(",parent,","]:
                j = items.index(";",i)
                yield items[i+2:j-1],items[j+1:]

    staged = list(arguments(stage))
    if len(staged)!=1:
        return False
    for original,tail in arguments(worker):
        if tail[:7]!=["}", "if", "(", "uwPc", "==", step, ")"] and tail[:6]!=["if","(","uwPc","==",step,")"]:
            continue
        if "UMSW_Park" not in tail or "uwHandoffResume" not in tail:
            continue
        stores = tail[tail.index("UMSW_Park"):]
        end = next((i for i,w in enumerate(stores) if w in {"UMSW_Sleep","uwHandoffResume"}),0)
        slots = {}
        for j,w in enumerate(stores[:end]):
            if w.startswith("uwData") and stores[j+1:j+5]==["[","uwSlot","]","="] and stores[j+6:j+7]==[";"]:
                if w in slots:
                    return False
                slots[w] = stores[j+5]
        args = staged[0][0]
        expanded = []
        j = 0
        while j<len(args):
            if args[j] in slots and args[j+1:j+4]==["[","i","]"]:
                expanded.append(slots[args[j]])
                j += 4
            else:
                expanded.append(args[j])
                j += 1
        if original==expanded:
            return True
    return False


def verify_staged(words, ends, rows, built):
    declared = {r.split("\t")[2] for r in rows if r.startswith("Supported\tControl\t")
                and " Staged worker verified." in r}
    plans = [row.split("\t") for row in rows if row.startswith("StagedChild49\t")]
    if declared!={r[2] for r in plans} or len(declared)!=len(plans):
        raise ValueError("Missing or duplicate staged child evidence")
    positions = [row.split("\t") for row in rows if row.startswith("StagedPosition49\t")]
    prior_rows = [r.split("\t") for r in rows if r.startswith("PriorPosition49\t")]
    prior = {r[2]:",".join(r[3:]) for r in prior_rows if len(r)==6 and r[1]=="Control"}
    coords = {r[2]:",".join(r[3:]) for r in positions if len(r)==6 and r[1]=="Control"}
    defaults = [row.split("\t") for row in rows if row.startswith("StagedDefault49\t")]
    unplaced = {r[2]:r[3] for r in defaults if len(r)==4 and r[1]=="Control"}
    images = {r[2]:r[3] for r in plans if r[-1]=="DialogControlCreate"}
    if (len(prior)!=len(prior_rows) or not prior.keys()<=unplaced.keys()
            or len(unplaced)!=len(defaults) or not unplaced.items() <= images.items()
            or len(coords)!=len(positions) or coords.keys() & unplaced.keys()
            or coords.keys() | unplaced.keys() != images.keys()):
        raise ValueError("Missing or duplicate staged coordinates")
    resets = [r.split("\t") for r in rows if r.startswith("StagedInheritance49\t")]
    if (any(len(r)!=4 for r in resets) or len({r[2] for r in resets})!=len(resets)
            or words.count("UMSF49_ResetLabel")!=len(resets)+bool(resets)):
        raise ValueError("Unmatched staged inheritance bindings")
    if resets:
        from ..templates import galaxy
        from ..parser.lexer import tokens
        from ..presentation import binding_key
        expected = "".join(t.text for t in tokens(galaxy("StagedInheritance49")))
        compact = "".join(words)
        if compact.count(expected)!=1:
            raise ValueError("Missing or altered staged inheritance recovery")
        for _,kind,child,parent in resets:
            key=binding_key(child,"Control")
            call=f'k="{key}";{child}=UMSF49_ResetLabel(k,{child},{parent});'
            if (kind!="Control" or compact.count(call)!=1 or
                    not any(r[2:4]==[child,parent] and r[-1]=="libNtve_gf_CreateDialogItemLabel" for r in plans)
                    or f"DialogLifetime\tDialog\t{parent}\tPrivate constructor, 1 children, explicit absence" not in rows):
                raise ValueError("Invalid inherited label recovery "+child)
    from .private_windows import verify as verify_private
    verify_private(words,ends,rows)
    if not plans:
        return
    supported = {(child,parent,native) for _,_,child,parent,native,codec,_ in built if codec=="Child"}
    # Omit string payloads from structural matching, including text containing Galaxy.
    literals = {}
    words = [f'"{literals.setdefault(w,len(literals))}"' if w.startswith('"') else w for w in words]
    names = {prefix+row[5] for row in plans for prefix in ("UMSW_Run","UMSW_StageUI")}
    bodies = {}
    for i,word in enumerate(words):
        if word in names and words[i-1]=="bool" and words[i+1]=="(":
            begin = ends[i+1]+1
            if words[begin]=="{":
                if word in bodies:
                    raise ValueError(f"Duplicate worker {word}")
                bodies[word] = words[begin+1:ends[begin]]
    seen = set()
    for _,role,path,parent,trigger,owner,step,maker in plans:
        native = _native(maker)
        if (role!="Control" or (path,parent,native) not in supported or (owner,step) in seen
                or not owner.isdecimal() or not step.isdecimal()):
            raise ValueError(f"Invalid staged control {path}")
        seen.add((owner,step))
        worker = bodies.get("UMSW_Run"+owner,[])
        stage = bodies.get("UMSW_StageUI"+owner,[])
        guard = ["if","(","step","==",step,")","{"]
        offsets = [i for i,w in enumerate(stage) if w=="if" and stage[i:i+7]==guard]
        if len(offsets)!=1:
            raise ValueError(f"Missing replay step for {path}")
        start = offsets[0]
        stop = next((i for i in range(start+1,len(stage)) if stage[i:i+3]==["if","(","step"]),len(stage))
        replay = "".join(stage[start:stop])
        create = f"UMSX_{maker}({parent},"
        if (not _projected_operands(stage[start:stop], worker, maker, parent, step)
                or "uwHandoffChild[i]=true;uwHandoff[i]="+create not in replay
                or "returnuwHandoff[i]>0;" not in replay):
            raise ValueError(f"Wrong replay constructor for {path}")
        # Restrict the evidence to a single generated allocation and park.
        chunks = "".join(worker).split("uwHandoffNew="+create)[1:]
        park = f"uwSlot=UMSW_Park({owner},{step},uwDelay,{trigger});"
        checks = [f"if(uwPc=={step}){{uwHandoffNew=uwHandoff[uwSlot];uwHandoff[uwSlot]=0;",
                  "uwHandoffResume=true;",park,"uwHandoff[uwSlot]=uwHandoffNew;uwHandoffChild[uwSlot]=true;",
                  "if(uwHandoffResume){"+path+"=uwHandoffNew;uwHandoffResume=false;}else{"+
                  path+"=DialogControlLastCreated();}"]
        if maker=="DialogControlCreate":
            import re
            if create+"c_triggerControlTypeImage);" not in replay:
                raise ValueError(f"Wrong staged image type for {path}")
        if path in prior:
            # Both branches must write the previous slot before publishing
            # the successor. A setter on the new handle changes semantics.
            update = f"UMSX_DialogControlSetPosition({path},PlayerGroupAll(),{prior[path]});"
            checks[-1] = (f"if(uwHandoffResume){{{update}{path}=uwHandoffNew;uwHandoffResume=false;}}"
                          f"else{{{update}{path}=DialogControlLastCreated();}}")
        if maker=="DialogControlCreate" and path in coords:
            # Match the saved and live cursor paths together. The same
            # coordinates must apply to the same image on either path.
            setter = "UMSX_DialogControlSetPosition("
            prefix = "if(uwHandoffResume){"+setter+"uwHandoffNew,"
            hits = re.findall(re.escape(prefix)+r"(PlayerGroupAll\(\),\w+,\w+,\w+)\);"+
                              re.escape(path+"=uwHandoffNew;"), "".join(worker))
            if hits!=["PlayerGroupAll(),"+coords[path]]:
                raise ValueError(f"Missing staged position for {path}")
            checks[-1] = (prefix+hits[0]+");"+path+"=uwHandoffNew;uwHandoffResume=false;}else{"+
                          setter+"DialogControlLastCreated(),"+hits[0]+");"+path+"=DialogControlLastCreated();}")
        valid = 0
        for chunk in chunks:
            chunk = chunk.split("uwHandoffNew=UMSX_",1)[0]
            cursor = 0
            for check in checks:
                pos = chunk.find(check,cursor)
                if pos<0:
                    break
                cursor = pos+len(check)
            else:
                valid += 1
        if valid!=1:
            raise ValueError(f"Unverified handoff for {path}")


def pending_slots(source, facts, report):
    """Report known cells independently of whether a cursor handoff is proven."""
    from ..source import shape

    sites = facts.get("pendingControlSlots", ())
    if not sites:
        return
    paths = {shape(path): path for status, kind, path, *_ in
             (line.split("\t") for line in report if line.startswith("Partial\tControl\t"))}
    # Offsets refer to the author AST. Walk the source once for all sites.
    previous, line = 0, 1
    for name, cell, offset in sorted(sites, key=lambda row: row[2]):
        line += source.count("\n", previous, offset)
        previous = offset
        if name in paths:
            report.append(f"PendingControlSlot50\tControl\t{paths[name]}\t{cell}\tMapScript.galaxy:{line}"
                          "\tFixed destination. Last-created handle requires a separate binding proof.")
