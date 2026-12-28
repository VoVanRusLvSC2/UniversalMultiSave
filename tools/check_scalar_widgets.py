"""Cross-check scalar widget reports against the packed script token stream."""
from collections import Counter
from ums_scenario.parser.lexer import tokens
from ums_scenario.presentation import binding_key


def scalar_widgets(rows):
    result = {}
    for row in rows:
        kind, *items = row.split("\t")
        if kind != "ScalarWidgetFactory":
            continue
        category, path = items[:2]
        key = binding_key(path, category)
        if category not in ("Dialog","Control") or key in result:
            raise ValueError(f"Invalid scalar widget {path}")
        result[key] = (category, path)
    return result


def _delayed_owners(rows, fields):
    """Late children must be absent from their owner's initial construction."""
    links = {row for row in rows if row.startswith("WidgetPreflight\t")}
    delayed = {}
    for row in rows:
        if not row.startswith("DelayedFactory48\t"):
            continue
        _, kind, path, owner = row.split("\t")
        key = binding_key(path, kind)
        parent = binding_key(owner, "Dialog")
        if (kind != "Control" or fields.get(key) != (kind, path)
                or fields.get(parent) != ("Dialog", owner) or key in delayed
                or f"WidgetPreflight\tControl\t{path}\t{owner}" not in links):
            raise ValueError(f"Invalid delayed control binding {path}")
        delayed[key] = parent
    return delayed


def _relative_windows(names, ends, fields, rows, definitions):
    """Both IDs must be registered before replay resolves the saved edge."""
    links = {}
    for row in rows:
        if not row.startswith("RelativeWindow48\t"):
            continue
        _, kind, child, parent = row.split("\t")
        if kind != "Dialog" or child == parent or child in links:
            raise ValueError(f"Invalid relative window {child}")
        links[child] = parent
    if not links:
        return
    endpoints = set(links) | set(links.values())
    for path in endpoints:
        key = binding_key(path, "Dialog")
        if fields.get(key) != ("Dialog", path):
            raise ValueError(f"Unbound relative window {path}")
        factory = definitions.get("UMSX_Scalar" + key)
        if not factory or "DialogSetPositionRelative" in names[slice(*factory)]:
            raise ValueError(f"Unsafe relative window constructor {path}")

    for phase, flag in (("UMS_AutoSave", "true"), ("UMS_AutoPrepareFields", "false")):
        starts = [i+3 for i, token in enumerate(names) if token == phase
                  and names[i+1:i+4] == ["(", ")", "{"]]
        if len(starts) != 1:
            raise ValueError(f"Missing relative window pass {phase}")
        start = starts[0]
        body = names[start+1:ends[start]]
        if body.count("UMSL47_LinkBegin") != 1 or body.count("UMSL47_LinkEnd") != 1:
            raise ValueError(f"Incomplete relative window pass {phase}")
        begin, end = body.index("UMSL47_LinkBegin"), body.index("UMSL47_LinkEnd")
        if begin >= end or body[end+1:end+5] != ["(", flag, ")", ";"]:
            raise ValueError(f"Invalid relative window order {phase}")
        seen = Counter()
        for i in range(begin, end):
            if body[i] != "UMSL47_Widget":
                continue
            close = ends[start+2+i] - start - 1
            if close >= end or body[close-4:close] != [",", "false", ",", flag]:
                continue
            seen["".join(body[i+4:close-4])] += 1
        for path in endpoints:
            if seen[path] != 1:
                raise ValueError(f"Missing or repeated relative window {path} in {phase}")


def _repair_flag(names, ends, site, path):
    """The same per-call flag must guard retirement and record successful creation."""
    field = [t.text for t in tokens(path)]
    tail = site + 5  # factory ( ) ; }
    flag = names[tail]
    if (not flag.startswith(("umsSiblingRepair49_", "umsLocal_umsSiblingRepair49_"))
            or names[tail+1:tail+3] != ["=", "UMSL47_Owns"]):
        raise ValueError(f"Missing sibling repair result for {path}")
    for i in range(site-1, 1, -1):
        if names[i-1] == "=" and names[i].startswith('"A'):
            break
        if names[i] != flag or names[i-2:i] != ["if", "("]:
            continue
        brace = ends[i-1]+1
        condition = names[i:brace]
        release = names[brace+1:ends[brace]]
        expected = ["UMSL47_ForgetControl", "(", *field, ")", ";",
                    "UMSL47_DialogControlDestroy", "(", *field, ")", ";", *field, "=", "0", ";"]
        if (release == expected and condition.count("UMSL47_Owns")==2
                and "UMSL47_ChildLive" in condition and '"UILive"' in condition and '"Slot47"' in condition):
            return flag
        break
    raise ValueError(f"Missing guarded sibling repair for {path}")


def verify_scalar_widgets(stream, ends, fields, rows=()):
    names = [t.text for t in stream]
    factories = {"UMSX_Scalar"+key:key for key in fields}
    definitions = {}
    prepare = None
    for i, name in enumerate(names[:-4]):
        if name not in factories and name != "UMS_AutoPrepareFields":
            continue
        if names[i-1] != "void" or names[i+1:i+4] != ["(",")","{"]:
            continue
        if name in definitions:
            raise ValueError(f"Duplicate scalar factory {name}")
        definitions[name] = (i+4, ends[i+3])
        if name == "UMS_AutoPrepareFields":
            prepare = definitions[name]
    if not prepare:
        raise ValueError("Missing prepare pass")
    calls = Counter()
    sites = {}
    active = None
    for i in range(*prepare):
        name = names[i]
        if names[i-1]=="=" and name.startswith('"A'):
            active = name.strip('"')
        if name in factories:
            if active!=factories[name] or names[i+1:i+4]!=["(",")",";"]:
                raise ValueError(f"Scalar invocation under wrong bank key {name}")
            calls[name]+=1
            sites[factories[name]] = i
    # Eager children are claimed by the parent. A delayed child instead
    # requires a matching preflight link and must never be claimed there.
    _relative_windows(names, ends, fields, rows, definitions)
    owners = _delayed_owners(rows, fields)
    ordered = set()
    repair_flags = set()
    for row in rows:
        if not row.startswith("SiblingOrder49\t"):
            continue
        paths = row.split("\t")[1:]
        keys = [binding_key(path, "Control") for path in paths]
        if (len(keys) < 2 or len(set(keys)) != len(keys) or ordered.intersection(keys)
                or any(k not in owners or k not in sites for k in keys)
                or len({owners[k] for k in keys}) != 1
                or keys != sorted(keys, key=sites.get)):
            raise ValueError(f"Invalid delayed sibling order {paths}")
        flags = {_repair_flag(names, ends, sites[k], fields[k][1]) for k in keys}
        if len(flags)!=1 or flags & repair_flags:
            raise ValueError(f"Crossed sibling repair flags {paths}")
        repair_flags.update(flags)
        ordered.update(keys)
    origins = {}
    for name,key in factories.items():
        if calls[name]!=1 or name not in definitions:
            raise ValueError(f"Missing scalar callback {name}")
        kind,path = fields[key]
        target = [x.text for x in tokens(path)]
        child = kind=="Control"
        getter = "UMSL47_DialogControlLastCreated" if child else "UMSL47_DialogLastCreated"
        claim = target+["=","UMSL47_Claim","(",f'"{key}"',",",str(child).lower(),",",getter,"(",")",")",";"]
        checked = bound = 0
        for i in range(*definitions[name]):
            if names[i:i+len(claim)]==claim:
                bound+=1
                if not checked:
                    raise ValueError(f"Claim before creation {path}")
            if not child and names[i]=="UMSL47_Claim" and names[i+4]=="true":
                ref=names[i+2].strip('"')
                if ref in fields:
                    if ref in owners:
                        raise ValueError(f"Duplicate parent claim for {ref}")
                    owners[ref]=key
            if names[i+1]!="(":
                continue
            fn = names[i].removeprefix("UMSX_")
            if fn not in ("DialogControlCreate","DialogCreate") and not fn.startswith("libNtve_gf_CreateDialogItem"):
                continue
            end = ends[i+1]
            if names[i-2:i]!=["if","("] or names[end+1:end+5]!=["<=","0",")","{"]:
                raise ValueError(f"Unchecked constructor {path}")
            failure = names[end+5:ends[end+4]]
            if '"UMS.VerifyError"' not in failure or failure[-2:]!=["return",";"]:
                raise ValueError(f"Missing constructor failure path {path}")
            if child == (fn!="DialogCreate"):
                checked+=1
                if child:
                    origins[key] = i+2
        if bound!=1 or checked!=1:
            raise ValueError(f"Incomplete creation and binding {path}")


    # Compare independently emitted paths. A valid key alone cannot tell
    # whether the constructor uses the window that originally claimed it.
    for key, start in origins.items():
        parent = owners.get(key)
        path = fields[key][1]
        if parent is None or sites[parent] >= sites[key]:
            raise ValueError(f"Missing or late parent for {path}")
        target = [x.text for x in tokens(fields[parent][1])]
        if names[start:start+len(target)+1] != target+[","]:
            raise ValueError(f"Wrong constructor parent for {path}")
        guard = ["if","(","UMSL47_Owns","(",f'"{parent}"',",","false",",",*target,")",
                 "&&","UMSL47_DialogLive","(",*target,")",")","{"]
        pos=sites[key]
        if names[pos-len(guard):pos] != guard:
            raise ValueError(f"Wrong parent generation guard for {path}")


def _late_constructor(names, start, replay):
    """Compare the constructor and any instant fade preceding the claim."""
    fade = ()
    # Inspect the preceding call, ignoring parentheses in nested arguments.
    if start and names[start-1] == ";":
        pos = _call_start(names, start-1)
        if pos is not None and names[pos] in ("UMSX_Fade", "DialogControlFadeTransparency"):
            if replay and names[pos] != "UMSX_Fade":
                return ()
            fade = tuple(names[pos+1:start])
            start = pos
    if replay:
        # A factory wraps the call in if (creator(...)<=0) { ... return; }.
        if start < 1 or names[start-1] != "}":
            return ()
        guard = start - 1
        while guard > 0 and names[guard] != "{":
            guard -= 1
        if names[guard-3:guard] != ["<=", "0", ")"]:
            return ()
        end = guard - 3
    else:
        end = start - 1
    pos = _call_start(names, end)
    if pos is None or not names[pos].removeprefix("UMSX_").startswith("libNtve_gf_CreateDialogItem"):
        return ()
    return tuple(names[pos:end]) + fade


def _call_start(names, end):
    """Find the callee for a token slice ending just after the closing parenthesis."""
    if end <= 1 or names[end-1] != ")":
        return None
    depth = 1
    pos = end - 1
    while pos > 0 and depth:
        pos -= 1
        depth += (names[pos] == ")") - (names[pos] == "(")
    return pos-1 if not depth and pos else None


def verify_source_claims(sources, fields, rows=()):
    """Check original registrations, including handlers moved into wait workers."""
    expected={}
    for key,(kind,path) in fields.items():
        child=kind=="Control"
        getter="UMSL47_DialogControlLastCreated" if child else "UMSL47_DialogLastCreated"
        expected[f'"{key}"']=([t.text for t in tokens(path)]+["="],
                             ["UMSL47_Claim","(",f'"{key}"',",",str(child).lower(),",",getter,"(",")",")",";"])
    required = {}
    for row in rows:
        if not row.startswith("RepeatedClaims48\t"):
            continue
        _,kind,path,count = row.split("\t")
        key = binding_key(path,kind)
        if (fields.get(key)!=(kind,path) or key in required or
                not count.isdecimal() or int(count)<2):
            raise ValueError(f"Invalid repeated claim inventory for {path}")
        required[key] = int(count)
    found=Counter()
    delayed = {f'"{key}"' for key in _delayed_owners(rows, fields)}
    constructors = {}
    replayed = set()
    for source in sources:
        if "UMSL47_Claim" not in source:
            continue
        names=[token.text for token in tokens(source)]
        depth=0
        replay=False
        for i,name in enumerate(names):
            if name=="{":
                if depth==0:
                    replay=(i>=4 and names[i-4]=="void" and names[i-3].startswith("UMSX_Scalar")
                            and names[i-2:i]==["(",")"])
                depth+=1
            elif name=="}":
                depth-=1
            if not depth or name!="UMSL47_Claim" or i+2>=len(names):
                continue
            key=names[i+2]
            if key not in expected or (replay and key not in delayed):
                continue
            lhs,rhs=expected[key]
            start=i-len(lhs)
            if (start<1 or names[start-1] not in ("{",";","}") or names[start:i]!=lhs or
                    names[i:i+len(rhs)]!=rhs):
                raise ValueError(f"Incorrect source widget claim for {key}")
            if key in delayed:
                ctor = _late_constructor(names, start, replay)
                if not ctor or constructors.setdefault(key, ctor) != ctor:
                    raise ValueError(f"Delayed constructor differs from source for {key}")
                if replay:
                    replayed.add(key)
                    continue
            found[key]+=1
    for key,count in required.items():
        actual=found[f'"{key}"']
        if actual!=count:
            raise ValueError(f"Expected {count} original claims for {fields[key][1]}, found {actual}")
    if delayed != replayed:
        raise ValueError("Missing delayed replay claims "+", ".join(sorted(delayed-replayed)))
    missing=set(expected)-found.keys()
    if missing:
        raise ValueError("Missing source widget claims "+", ".join(sorted(missing)))


def verify_inherited_labels(stream, ends, rows):
    labels=[row.split("\t")[1:3] for row in rows if row.startswith("InheritedLabel\t")]
    if not labels:
        return 0
    fields=scalar_widgets(rows)
    bodies={}
    for i, t in enumerate(stream[:-2]):
        if t.text not in ("UMS_AutoCheckFields","UMS_AutoPrepareFields") or stream[i+1].text!="(":
            continue
        brace=ends[i+1]+1
        if stream[brace].text=="{":
            bodies[t.text]="".join(a.text for a in stream[brace+1:ends[brace]])
    check=bodies.get("UMS_AutoCheckFields","")
    prepare=bodies.get("UMS_AutoPrepareFields","")
    if len(set(child for child,_ in labels))!=len(labels):
        raise ValueError("Duplicate label reset")
    for child,owner in labels:
        key=binding_key(child,"Control")
        parent=binding_key(owner,"Dialog")
        if fields.get(key)!=("Control",child) or fields.get(parent)!=("Dialog",owner):
            raise ValueError("Unregistered label family "+child)
        record=f'if(!UMSL47_LabelRecord("{key}","{parent}")){{DataTableSetString(true,"UMS.Block","Missing label state {child}");returnfalse;}}'
        reset=(f'k="{key}";if(UMSL47_Owns(k,true,{child})&&(UMSL47_Owns("{parent}",false,{owner})'
               f'&&UMSL47_DialogLive({owner})&&UMSL47_ChildLive({child},{owner}))'
               f'&&DialogControlGetType({child})==c_triggerControlTypeLabel&&UMSL47_LabelReset(k,{child}))'
               f'{{UMSL47_ForgetControl({child});UMSL47_DialogControlDestroy({child});{child}=0;}}')
        replay=f'UMSL47_Widget(k,{child},true,false);UMSL47_LabelApplied(k,{child});'
        if check.count(record)!=1 or prepare.count(reset)!=1 or prepare.count(replay)!=1:
            raise ValueError("Missing or unguarded label reset "+child)
        section=prepare.partition(reset)[2].partition('k="A')[0]
        if replay not in section or f'UMSX_Scalar{key}();' not in section.partition(replay)[0]:
            raise ValueError("Wrong restore order for label "+child)
    return len(labels)


def verify_image_pairs(stream,ends,rows):
    """Match both members and the slot suffix in each phase of the packed map."""
    pairs=[line.split("\t")[1:3] for line in rows if line.startswith("ImagePair\t")]
    if not pairs:
        return 0
    code={}
    targets={"UMS_AutoCheckFields","UMS_AutoSave","UMS_AutoPrepareFields"}
    targets.update("UMSX_UI"+binding_key(panel,"Dialog") for panel,_ in pairs)
    for i,tok in enumerate(stream[:-2]):
        if tok.text not in targets or stream[i+1].text!="(":
            continue
        brace=ends[i+1]+1
        if stream[brace].text=="{":
            code[tok.text]="".join(a.text for a in stream[brace+1:ends[brace]])
    if len(code)!=3+len(pairs) or len({child for parent,child in pairs})!=len(pairs):
        raise ValueError("Incomplete image pair phases or duplicate control")
    for panel,child in pairs:
        key=binding_key(panel,"Dialog")
        image=binding_key(child,"Control")
        slot="i0" if "[i0]" in panel else ""
        if bool(slot)!=("[i0]" in child):
            raise ValueError("Inconsistent image index "+panel)
        suffix='+"_"+IntToString(i0)' if slot else ''
        start=f'k="{key}"{suffix};'

        def ordered(fn,*parts):
            _,sep,rest=code[fn].partition(start)
            rest=rest.partition('k="A')[0]
            if not sep:
                raise ValueError("Missing image pair "+panel+" in "+fn)
            for part in parts:
                _,sep,rest=rest.partition(part)
                if not sep:
                    raise ValueError("Incorrect image pair "+panel+" in "+fn+" at "+part)

        ordered("UMS_AutoSave",f'UMS_SaveBool(k+"Live",{panel}>0);',f'if({panel}<=0&&{child}<=0)',
                'UMS_SaveInt(k+"Pair47",1);',f'DialogControlGetDialog({child})=={panel}',
                f'DialogControlGetType({child})==c_triggerControlTypeImage','UMS_SaveInt(k+"Pair47",2);',
                '"UMS.Block","Inconsistent image pair "+k);return;')
        ordered("UMS_AutoCheckFields",'UMS_LoadInt(k+"Pair47")!=1&&UMS_LoadInt(k+"Pair47")!=2',
                'UMS_LoadBool(k+"Live")!=(UMS_LoadInt(k+"Pair47")==2)',
                '"UMS.Block","Invalid image pair "+k);returnfalse;')
        factory=code["UMSX_UI"+key]
        mark=f'umsPair{key}=DialogLastCreated();'
        before,sep,after=factory.partition(mark)
        failure=f'<=0){{UMSX_DialogDestroy(umsPair{key});DataTableSetString(true,"UMS.VerifyError"'
        if (not sep or 'if(DialogCreate(' not in before or failure not in after
                or not after.startswith(("if(libNtve_gf_CreateDialogItemImage(","if(UMSX_libNtve_gf_CreateDialogItemImage("))
                or f'{panel}=DialogLastCreated();{child}=DialogControlLastCreated();' not in after.partition(failure)[2]):
            raise ValueError("Missing constructor cleanup or handle publication "+panel)
        check=f'DialogControlGetDialog({child})!={panel}||DialogControlGetType({child})!=c_triggerControlTypeImage'
        ordered("UMS_AutoPrepareFields",check,'"UMS.VerifyError","Cannot replace foreign image "+k);return;',
                'if(UMS_LoadInt(k+"Pair47")==1){',f'UMS_RegisterControl("{image}"{suffix},0);',
                f'UMSL47_ForgetControl({child});','UMS_RegisterDialog(k,0);',f'UMSX_DialogDestroy({panel});',
                f'{child}=c_invalidDialogControlId;',f'{panel}=c_invalidDialogId;',
                f'if(UMS_LoadInt(k+"Pair47")==2&&{panel}<=0)',f'UMSX_UI{key}({slot});',check,
                '"UMS.VerifyError","Image pair recreation failed "+k);return;')
    return len(pairs)


def verify_widget_preflight(stream, ends, rows, expected):
    """Check parent keys and array suffixes in the packed pre-mutation pass."""
    links = {}
    for row in rows:
        if not row.startswith("WidgetPreflight\t"):
            continue
        _,kind,path,parent = row.split("\t")
        key = binding_key(path,kind)
        if key in links or (kind=="Dialog") != (parent=="-"):
            raise ValueError(f"Invalid UI preflight link {path}")
        links[key] = (path,parent)
    if not links:
        return 0  # older archives
    repairs = {}
    payloads = {}
    for entry in rows:
        if entry.startswith("LoopPayload50\t"):
            _,kind,path,marker = entry.split("\t")
            key = binding_key(path,kind)
            if kind!="Control" or marker not in ("@artwork","@caption") or key in payloads:
                raise ValueError(f"Invalid loop payload {path}")
            payloads[key] = marker
    direct = {r.split("\t")[2] for r in rows if r.startswith("DirectClaim48\tControl\t")}
    borrowed = {r.split("\t")[2] for r in rows if r.startswith("BorrowedSlot48\tControl\t")}
    for row in rows:
        if not row.startswith("LoopRepair50\t"):
            continue
        _,kind,path,parent,low,high=row.split("\t")
        key=binding_key(path,kind)
        if (kind!="Control" or path not in direct | borrowed or not path.endswith("[i0]") or "[" in parent
                or key in repairs or key in expected or links.get(key)!=(path,parent)
                or not 0<=int(low)<int(high)<=512):
            raise ValueError(f"Invalid loop repair {path}")
        if path in borrowed:
            required = (
                f"BorrowedReplay49\tControl\t{path}\t{parent}",
                f"BorrowedControl48\t{path}\t{key}",
                f"OwnedPosition\tControl\t{path}",
            )
            typed = f"RegisteredControl49\tControl\t{path}\t{parent}\t"
            if (path in direct or any(rows.count(r)!=1 for r in required)
                    or sum(r.startswith(typed) for r in rows)!=1):
                raise ValueError(f"Missing borrowed replay transfer evidence for {path}")
        repairs[key]=(low,high)
    from ums_scenario.verification.layer_rows import verify_layers
    layers = verify_layers(stream, ends, rows, links, direct, set(expected) | repairs.keys())
    if not payloads.keys() <= repairs.keys() or set(links)!=set(expected)|repairs.keys()|layers.keys():
        raise ValueError("Incomplete UI preflight inventory")
    for pos,t in enumerate(stream[:-1]):
        if t.text!="UMS_AutoCheckFields" or stream[pos+1].text!="(":
            continue
        start=ends[pos+1]+1
        if stream[start].text!="{":
            continue
        body="".join(t.text for t in stream[start+1:ends[start]])
        for key,(path,parent) in links.items():
            suffix='+"_"+IntToString(i0)' if "[i0]" in path else ""
            if key in layers and "[i1]" in path:
                suffix += '+"_"+IntToString(i1)'
            owner='""'
            if parent!="-":
                target=binding_key(parent,"Dialog")
                if target not in links or links[target]!=(parent,"-"):
                    raise ValueError(f"Unknown parent for {path}")
                owner=f'"{target}"'+("" if key in repairs or key in layers else suffix)
            prefix=f'k="{key}"{suffix};if(!UMSL48_WidgetRecord(k,{owner})){{'
            check=prefix+f'DataTableSetString(true,"UMS.Block","Invalid UI binding {path} "+k);returnfalse;}}'
            if key in repairs:
                low,high=repairs[key]
                check+=f'if((i0<{low}||i0>={high})&&UMS_LoadInt(k+"Slot47")!=1){{'
                check+='DataTableSetString(true,"UMS.Block","Invalid constructor index "+k);returnfalse;}'
                marker=payloads.get(key)
                _verify_loop_repair(stream,ends,path,owner,parent,key,low,high,marker,path in borrowed)
                if marker:
                    native="Image" if marker=="@artwork" else "Label"
                    probe="Artwork" if native=="Image" else "Caption"
                    check+=(f'if(!UMSF49_Registered(k,0,0,c_triggerControlType{native},true)){{returnfalse;}}'
                            f'if(UMS_LoadInt(k+"Slot47")==2&&(!UMSL48_Has{probe}(k))){{'
                            'DataTableSetString(true,"UMS.Block","Missing UI constructor data "+k);returnfalse;}')
            check += layers.get(key, "")
            if body.count(check)!=1:
                raise ValueError(f"Missing UI preflight for {path}")
        return len(links)
    raise ValueError("Missing UI preflight pass")


def _verify_loop_repair(stream,ends,path,owner,parent,key,low,high,marker=None,borrowed=False):
    """Match the scalar owner stamp separately from the indexed child key."""
    bodies={}
    factory="UMSX_Scalar"+binding_key(parent,"Dialog")
    for i,t in enumerate(stream[:-2]):
        if t.text in {"UMS_AutoPrepareFields","UMS_AutoSave",factory} and stream[i+1].text=="(":
            begin=ends[i+1]+1
            if stream[begin].text=="{":
                bodies[t.text]="".join(x.text for x in stream[begin+1:ends[begin]])
    prepare=bodies.get("UMS_AutoPrepareFields","")
    slot=f'"{key}"+"_"+IntToString(i0)'
    guard=f'UMSL47_Owns({owner},false,{parent})&&UMSL47_DialogLive({parent})'
    owned=f'UMSL47_Owns(k,true,{path})&&({guard}&&UMSL47_ChildLive({path},{parent}))'
    capture=f'k={slot};if({owned}){{UMS_SaveInt(k+"Slot47",2);'
    gate=f'if(i0>={low}&&i0<{high}&&{guard}){{if('
    claim=f'{path}=UMSL47_Claim({slot},true,UMSL47_DialogControlLastCreated());'
    window=prepare.partition(f'k={slot};')[2].partition('i0+=1;')[0]
    if borrowed:
        from ums_scenario.compiler.layer_rows import borrowed_guard
        prefix = borrowed_guard(path,int(low),int(high)).replace("@field",parent)
        check = "".join(t.text for t in tokens(prefix))
        replay = factory+"();"
        if (marker or bodies.get("UMS_AutoSave","").count(capture)!=1 or
                prepare.count(check)!=1 or prepare.count(replay)!=1 or
                not prepare.index(check)<prepare.index(replay)<prepare.find(f'k={slot};') or
                claim in window or f'UMSL47_DialogControlDestroy({path});' not in window):
            raise ValueError(f"Incomplete borrowed replay transfer for {path}")
        return
    creator=window.partition(gate)[2].removeprefix("UMSX_")
    if marker:
        artwork=marker=="@artwork"
        capture+=f"UMSL48_CheckArtwork(k,{path});" if artwork else f"UMSL48_CheckContent(k,{path},true);"
        seed=("UMSL48_Artwork(" if artwork else "UMSL48_Caption(")+slot+")"
        initial=bodies.get(factory,"")
        if (creator.partition(claim)[0].count(seed)!=1 or initial.count(seed)!=1 or
                initial.count(claim)!=1 or initial.index(seed)>initial.index(claim) or
                f"for(i0={low};i0<{high};i0+=1)" not in initial):
            raise ValueError(f"Missing journal constructor for {path}")
    elif "UMSL48_Caption(" in creator.partition(claim)[0] or "UMSL48_Artwork(" in creator.partition(claim)[0]:
        raise ValueError(f"Unreported loop payload {path}")
    stock=tuple(f"libNtve_gf_CreateDialogItem{kind}({parent}," for kind in ("Label","Button","Image","CheckBox"))
    if (bodies.get("UMS_AutoSave","").count(capture)!=1 or window.count(gate)!=1 or
            not creator.startswith(stock) or ")<=0){" not in creator.partition(claim)[0] or
            window.count(claim)!=1 or window.index(gate)>window.index(claim) or
            f'UMSL47_DialogControlDestroy({path});' not in window):
        raise ValueError(f"Incomplete loop repair for {path}")


def migrated_claims(previous, current, fields):
    """Keep the original writer assertion after an observed slot gains a factory.

    This is supplemental evidence. The inventory diff still reports every
    removed mechanism, including legitimate changes in ownership strategy.
    """
    def entries(lines, tag):
        return Counter(tuple(line.split("\t")[1:3]) for line in lines if line.startswith(tag+"\t"))

    lost = entries(previous, "DirectClaim48") - entries(current, "DirectClaim48")
    preflight = entries(current, "WidgetPreflight")
    result = []
    for (kind,path), count in sorted(lost.items()):
        key = binding_key(path,kind)
        if count != 1 or fields.get(key) != (kind,path) or preflight[kind,path] != 1:
            raise ValueError(f"Unverified direct claim migration for {path}")
        result.append(f"DirectClaim48\t{kind}\t{path}\tPrevious generation check")
    return result
