"""Preserve the proof of startup window validation in the packed script."""
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def _verify_retained(words, ends, rows, paths):
    # A same-named replacement that destroys the owner invalidates the
    # startup guarantee even when the new control IDs look plausible.
    claims = [line.split("\t") for line in rows if line.startswith("FixedHide50\t")]
    helper = "UMSL47_HideDialog"
    if not claims and helper not in words:
        return
    origins = []
    observed = set()
    for i, word in enumerate(words):
        if word!=helper or words[i+1:i+2]!=["("]:
            continue
        close = ends[i+1]
        if words[close+1:close+2]==["{"]:
            origins.append(words[i-1:ends[close+1]+1])
        elif words[i-1]!="void":
            observed.add("".join(words[i+2:close]))
    expected = sorted([["FixedHide50","Dialog",name] for name in paths & observed])
    if sorted(claims)!=expected or (claims and origins!=[[t.text for t in tokens(galaxy("RetainDialog"))]]):
        raise ValueError("Invalid retained startup dialog helper or owner")


def verify(words, ends, rows, roots, *, packed_script=False):
    from .live_owners import _join
    eager = {}
    bounded = {}
    projections = {}
    for row in rows:
        if row.startswith("FixedBounded50\t"):
            parent = row.split("\t")[2]
            if parent in bounded:
                raise ValueError("Duplicate bounded family "+parent)
            bounded[parent] = row
        if row.startswith("FixedProjection50\t"):
            parent = row.split("\t")[2]
            if parent in projections:
                raise ValueError("Duplicate projected family "+parent)
            projections[parent] = row
    typed = {r.split("\t")[2] for r in rows if r.startswith("Supported\tControl\t")}
    bindings = [r.split("\t") for r in rows if r.startswith("BuilderControl49\tControl\t")]
    for item in rows:
        if not item.startswith("FixedBuilder50\t"):
            continue
        _, kind, parent, csv = item.split("\t")
        members = sorted(r[2] for r in bindings if r[3]==parent and (parent in bounded or r[5]==("Raw48" if parent in projections else "Child")))
        if (not members or sorted(csv.split(","))!=members or not set(members)<=typed or
                kind!="Dialog" or parent in eager or parent in roots or "[" in parent):
            raise ValueError("Invalid fixed builder family "+parent)
        factory = "UMSX_UI"+binding_key(parent, "Dialog")
        starts = [i for i, word in enumerate(words) if word==factory and words[i+1:i+4]==["(",")","{"]]
        if len(starts)!=1:
            raise ValueError("Missing or repeated startup constructor "+parent)
        start = starts[0]+3
        if parent in bounded:
            from .bounded_roster import verify as verify_bounded
            verify_bounded(parent, bounded.pop(parent), csv, words[start+1:ends[start]], rows,
                           packed_script)
            eager[parent] = len(members)
            continue
        if parent in projections:
            from .projected_roster import verify_projection
            verify_projection(parent, projections.pop(parent), csv, words[start+1:ends[start]], rows)
            eager[parent] = len(members)
            continue
        # Compare actual assignment order. A set comparison would admit
        # reversed siblings and change which overlapping control gets clicks.
        created = []
        for i in range(start+2, ends[start]):
            if words[i]!="DialogControlLastCreated" or words[i-1]!="=":
                continue
            # Include the record root. Two structs can share a member name.
            begin=i-2
            while begin>=start+3 and words[begin-1]==".":
                begin-=2
            created.append("".join(words[begin:i-1]))
        # Presets allocate in separate child factories. Require both the
        # original AST order and the physical order of calls in preparation.
        presets = [line.split("\t") for line in rows if line.startswith(f"WindowPreset\t{parent}\t")]
        if presets:
            if created or len(presets)!=1 or presets[0][3]!=csv:
                raise ValueError("Changed startup child order "+parent)
            prepare = [i+3 for i, word in enumerate(words) if word=="UMS_AutoPrepareFields"
                       and words[i+1:i+4]==["(",")","{"]]
            if len(prepare)!=1:
                raise ValueError("Missing or repeated startup preparation "+parent)
            names = {"UMSX_Child"+binding_key(child,"Control"):child for child in members}
            body = words[prepare[0]+1:ends[prepare[0]]]
            sequence = [word for word in body if word==factory or word in names]
            if not sequence or sequence[0]!=factory or sequence.count(factory)!=1:
                raise ValueError("Invalid startup parent order "+parent)
            created = [names[word] for word in sequence[1:]]
        if created!=csv.split(","):
            raise ValueError("Changed startup child order "+parent)
        eager[parent] = len(members)
    if projections or bounded:
        raise ValueError("Unbound projected family")
    roots = {**roots, **eager}
    verify_slots(words, ends, rows, roots)
    records = [row.split("\t") for row in rows if row.startswith("FixedWindow49\t")]
    paths = {r.split("\t")[2] for r in rows if r.startswith("Supported\tDialog\t")
             and "\tFixed startup window." in r}
    _verify_retained(words, ends, rows, paths)
    families = [row.split("\t") for row in rows if row.startswith("AtomicWindow50\t")]
    atomic = {r.split("\t")[2] for r in rows if r.startswith("Supported\tDialog\t")
              and "\tAtomic startup family." in r}
    if (len(families)!=len(atomic) or atomic!={r[2] for r in families}
            or not atomic<=roots.keys() or atomic & paths):
        raise ValueError("Incomplete atomic window inventory")
    if not atomic and any(r.startswith("OnceWindow50\t") for r in rows):
        raise ValueError("Delayed window missing its family")
    if not eager.keys()<=paths:
        raise ValueError("Unverified fixed builder surface")
    if not records and not paths and not atomic:
        return
    if len(records)!=len(paths) or paths!={r[2] for r in records} or not paths<=roots.keys():
        raise ValueError("Incomplete fixed window inventory")
    cells={}
    for item in rows:
        if not item.startswith("FixedCell49\t"):
            continue
        _,role,name,slot,width=item.split("\t")
        if (role!="Dialog" or name not in paths or name in cells or not name.endswith("[i0]") or
                not slot.isdecimal() or not width.isdecimal() or int(slot)>=int(width)):
            raise ValueError("Invalid startup grid cell "+name)
        cells[name]=(slot,width)
    helper = "UMSF49_FixedSurface"
    indexed = "UMSF49_FixedCell"
    # The table instrumentation wraps dynamic keys. UMSX_TableKey returns
    # reserved UMS.* channels unchanged. Require both writes to match one stage.
    source = galaxy("FixedWindow49")
    packed = source.replace("DataTableSetString(true,error,", "DataTableSetString(true,UMSX_TableKey(error),")
    templates = [[t.text for t in tokens(text)] for text in (source, packed)]
    bodies = {}
    for i,word in enumerate(words[:-2]):
        if word not in {"UMS_AutoCheckFields","UMS_AutoSave","UMS_AutoRestore","UMS_AutoPrepareFields",helper,indexed} or words[i+1]!="(":
            continue
        brace=ends[i+1]+1
        if words[brace]!="{":
            continue
        if word in bodies:
            raise ValueError("Duplicate fixed window stage "+word)
        bodies[word]=_join(words[brace:ends[brace]])
        if word==helper and words[i-1:ends[brace]+1] not in templates:
            raise ValueError("Changed startup surface checks")
        if word==indexed and words[i-1:ends[brace]+1]!=[t.text for t in tokens(galaxy("FixedCell49"))]:
            raise ValueError("Changed fixed cell checks")
    expected_calls=2*(len(paths)-len(cells))+1+int(bool(cells or atomic))
    # Both history modes use the same head and slot checks. The emitter
    # never installs both journals, even with multiple retained windows.
    histories = {row.split("\t",1)[0] for row in rows
                 if row.startswith(("ArtHistory49\t", "FamilyHistory50\t", "PairHistory50\t"))}
    if len(histories)>1:
        raise ValueError("Conflicting window history modes")
    if histories:
        expected_calls+=2
    if cells or atomic:
        if (indexed not in bodies or
                words.count(indexed)!=2*(len(cells)+len(atomic))+1 or
                (cells and "inti0;" not in bodies.get("UMS_AutoCheckFields",""))):
            raise ValueError("Incomplete fixed cell checks")
    elif indexed in bodies:
        raise ValueError("Unreported fixed cell guard")
    if helper not in bodies or words.count(helper)!=expected_calls:
        raise ValueError("Missing startup surface check")
    if families:
        from .atomic_windows import verify_atomic
        verify_atomic(words, bodies, rows, families)
    from .bounded_roster import guards
    for record in rows:
        if record.startswith("FixedBounded50\t"):
            for guard in guards(record,rows):
                marker = "".join(t.text for t in tokens(guard))
                if bodies.get("UMS_AutoCheckFields","").count(marker)!=1:
                    raise ValueError("Missing startup control preflight "+record.split("\t")[2])
    for _,kind,path,creator,callback,handle,*chain in records:
        key=binding_key(path,"Dialog")
        before=f'if(!{helper}("{key}",0,true)){{returnfalse;}}'
        after=(f'if(!UMSF49_VerifyWindow(k,{path})){{return;}}'
               f'if(!{helper}(k,{path},false)){{return;}}')
        if path in eager:
            guard = f'if(UMS_LoadBool(k+"Live")&&{path}<=0){{UMSX_UI{key}();}}'
            if bodies.get("UMS_AutoPrepareFields","").count(guard)!=1:
                raise ValueError("Missing startup builder "+path)
        if path in cells:
            slot,width=cells[path]
            before=(f'i0=0;while(i0<{width}){{if(!{indexed}("{key}_"+IntToString(i0),'
                    f'{path},i0=={slot},true)){{returnfalse;}}i0+=1;}}')
            after=(f'if(!UMSF49_VerifyWindow(k,{path})){{return;}}'
                   f'if(!{indexed}(k,{path},i0=={slot},false)){{return;}}')
        if (kind!="Dialog" or not chain or chain[-1]!="InitMap" or not creator
                or not any(r.startswith(f"Supported\ttrigger\t{handle}\tSingle startup binding {callback}, TriggerAddEventMapInit.") for r in rows)
                or bodies.get("UMS_AutoCheckFields","").count(before)!=1
                or bodies.get("UMS_AutoRestore","").count(after)!=1):
            raise ValueError("Invalid fixed window binding "+path)


def verify_slots(words, ends, rows, roots):
    """Match the exact set of saved coordinates to the pre-mutation scan."""
    from .live_owners import _join
    records = [r.split("\t") for r in rows if r.startswith("WindowSlots50\t")]
    if len(records)!=len(roots) or {r[2] for r in records}!=set(roots):
        raise ValueError("Incomplete dialog preflight inventory")
    if not records:
        return
    phases = {}
    for i, word in enumerate(words[:-2]):
        if word not in {"UMS_AutoCheckFields","UMS_AutoSave"} or words[i+1]!="(":
            continue
        brace = ends[i+1]+1
        if words[brace]=="{":
            if word in phases:
                raise ValueError("Duplicate dialog phase "+word)
            phases[word] = _join(words[brace:ends[brace]])
    check = phases.get("UMS_AutoCheckFields","")
    save = phases.get("UMS_AutoSave","")
    guard = "".join(t.text for t in tokens(galaxy("WindowSlot50")))
    for _, role, parent, shape in records:
        sizes = [] if shape=="-" else shape.split(",")
        if (role!="Dialog" or len(sizes)!=parent.count("[")
                or any(not n.isdecimal() or int(n)<1 for n in sizes)):
            raise ValueError("Invalid dialog dimensions "+parent)
        axes = [f"i{i}" for i in range(len(sizes))]
        prefix = "".join(f"{axis}=0;while({axis}<{n}){{" for axis,n in zip(axes,sizes))
        prefix += 'k="'+binding_key(parent,"Dialog")+'"'
        prefix += "".join('+"_"+IntToString('+axis+')' for axis in axes)+";"
        suffix = "".join(axis+"+=1;}" for axis in reversed(axes))
        if (check.count(prefix+guard+suffix)!=1
                or save.count(prefix+f'UMS_SaveBool(k+"Live",{parent}>0);')!=1):
            raise ValueError("Missing or misbound dialog preflight "+parent)
