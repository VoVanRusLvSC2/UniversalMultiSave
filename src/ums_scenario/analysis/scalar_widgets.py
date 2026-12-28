"""Generation-checked UI projections from a single editable include."""
from collections import Counter
import json

from ..frontend.recovery_ast import _parser_input, _worker_parser, index
from ..presentation import binding_key
from ..parser.lexer import tokens
from ..source import shape


_CREATORS = {"DialogCreate", "DialogControlCreate"} | {
    "libNtve_gf_CreateDialogItem"+kind for kind in
    ("Button", "CheckBox", "Image", "Label")
}


def stamp_edits(tree, fields, indexed=()):
    ends = {start:end for start,end,_,name,arity in tree["calls"]
            if name in ("DialogLastCreated", "DialogControlLastCreated") and not arity}
    edits = {}
    slots = {start:field[:-2]+"["+slot+"]" for field,slot,start in tree["widgets"].get("literalSlots", ())
             if field in indexed}
    for field, kind, start in tree["widgets"]["registrations"]:
        if start in slots or (field in fields and "[" not in field):
            field = slots.get(start, field)
            key = binding_key(field, kind)
            edits[start] = (ends[start], f'UMSL47_Claim("{key}",{str(kind=="Control").lower()},')
    return edits


def _project(body, required, indexed=(), *, bounded_loop=False, borrowed=(), layered=False):
    # Parse the emitted fragment afresh. Offsets in the original file need
    # not agree after dropping comments, rewriting fades or moving prefixes.
    # Standalone projections lack the surrounding declarations needed to
    # resolve handwritten globals. Materialize only known scalar handles
    # in the analysis copy. The returned body never contains this prologue.
    declarations = "".join(f"int {name};" for name in sorted(set(required))
                           if name.isascii() and name.isidentifier() and not name.startswith("gv_"))
    code = declarations + "void UMSL47_Project() {" + body + "\n}"
    tree = index(code)
    sites = tree["widgets"]["registrations"]
    if tree["errors"] or Counter(x[0] for x in sites) != Counter(required):
        return None
    edits = {start:(end, prefix+"UMSL47_"+code[start:end]+")")
             for start,(end,prefix) in stamp_edits(tree, required, indexed).items()}
    # Array members are bound by the constructor as one family. Record their
    # actual owner without inventing an independent slot factory.
    axes = {start:indices for _,indices,start in tree["widgets"].get("claimSlots", ())}
    for field, kind, start in sites:
        if "[" in field and field not in indexed:
            if kind!="Control":
                return None
            if bounded_loop or field in borrowed:
                # Direct and worker-held cells share the allocation key.
                # A bare LastCreated observer cannot prove slot ownership
                # after the original window has been destroyed.
                rank = field.count("[]")
                if not bounded_loop or rank not in ((1, 2) if layered else (1,)) or len(axes.get(start) or ()) != rank:
                    return None
                from .widget_claims import _address
                key = _address(field, kind, axes[start])
                end = next(b for a,b,*_ in tree["calls"] if a==start)
                edits[start] = (end, f'UMSL47_Claim({key},true,UMSL47_{code[start:end]})')
            else:
                edits[start] = (start,"UMSL47_")
    # A failed constructor may leave LastCreated pointing to an unrelated ID.
    # Check its result before any setter, getter or claim can touch that ID.
    stream = list(tokens(code))
    before = {b.start:a.text for a,b in zip(stream, stream[1:])}
    after = {a.end:b for a,b in zip(stream, stream[1:])}
    for start,end,_,name,_ in tree["calls"]:
        if name=="DialogControlFadeTransparency":
            edits[start]=(start+len(name),"UMSX_Fade")
            continue
        if name not in _CREATORS:
            if name.startswith("libNtve_gf_CreateDialogItem"):
                return None
            continue
        terminator = after.get(end)
        allowed = (";", "{", "}") if bounded_loop else (";", "{")
        if before.get(start) not in allowed or not terminator or terminator.text!=";":
            return None
        edits[start] = (terminator.end, 'if ('+code[start:end]+'<=0) { '
                        'DataTableSetString(true,"UMS.VerifyError","Widget constructor failed '
                        +required[0]+'"); return; }')
    for start,(end,replacement) in sorted(edits.items(), reverse=True):
        code = code[:start] + replacement + code[end:]
    return code.partition("{")[2][:-1]


def _integer_leaves(tree, candidates):
    """Resolve a typed scalar or terminal array without crossing an escaped record."""
    state = tree["state"]
    globals_ = {name:(kind,dims) for name,kind,dims,_ in state["globals"]}
    members = {(kind,field):(t,dims) for kind,fields in state["records"]
               for field,t,dims,_ in fields}
    unsafe = set(tree["widgets"]["unsafeScalar"]) | set(tree["widgets"]["invalidWrites"])
    whole = set(tree.get("wholeRecords", ()))
    for path in sorted(candidates):
        leaf = path.removesuffix("[]").removesuffix("[]")
        if "[" in leaf or path in unsafe or leaf in unsafe:
            continue
        root, *parts = leaf.split(".")
        # wholeRecords includes indexed global reads. It signals escape
        # only when walking through a record, never for a plain int array.
        if root in unsafe or (parts and root in whole):
            continue
        kind,dims = globals_.get(root,(None,()))
        prefix = root
        for member in parts:
            if dims or prefix in unsafe or kind is None:
                break
            kind,dims = members.get((kind,member),(None,()))
            prefix += "." + member
        else:
            if kind == "int":
                yield path,dims


def _record_handles(tree, candidates):
    return [path for path,dims in _integer_leaves(tree,candidates)
            if "." in path and not dims and "[" not in path]


def _fixed_slots(tree, candidates, counts, observed):
    """Keep control arrays atomic. A dialog array can have independent windows."""
    from .globals import extent
    constants = {name:int(value) for name,value in tree["intConstants"]
                 if value.isascii() and value.isdecimal() and len(value)<10}
    sizes = {name:extent([t.text for t in tokens(dims[0])],constants) or 0
             for name,dims in _integer_leaves(tree,candidates)
             if name.endswith("[]") and len(dims)==1}
    sites = {}
    for name,slot,_ in tree["widgets"].get("literalSlots", ()):
        if len(slot)>10 or not 0<=int(slot)<sizes.get(name,0) or str(int(slot))!=slot:
            continue
        sites.setdefault(name,Counter())[name[:-2]+"["+slot+"]"]+=1
    return {name:slots for name,slots in sites.items() if sum(slots.values())==counts[name]
            and (observed[name]=="Dialog" or len(slots)==counts[name])}


def _indexed_families(plan, slots, observed, candidates):
    """Bind each literal child to its proven owner, including uneven groups."""
    result = {}
    for owner, windows in slots.items():
        if observed[owner] != "Dialog":
            continue
        parents, children = {}, {}
        claimed = set()
        for window, writers in sorted(windows.items()):
            members = plan.get("registered", {}).get(window)
            if writers!=1 or not members or window not in plan["dialogs"]:
                # These windows still need their own capture and generation
                # checks. Never treat another writer as an unused array cell.
                continue
            names = [shape(m) for m in members]
            if len(set(members)) != len(members) or claimed.intersection(members):
                break
            if any(n not in candidates or observed.get(n)!="Control" or
                   (m!=n and m not in slots.get(n, ())) or
                   plan["children"].get(m, ("",))[0] != window for m,n in zip(members,names)):
                break
            body = _project(plan["dialogs"][window], [owner,*names], {owner,*names})
            if not body:
                break
            parents[window] = body
            claimed.update(members)
            for m,n in zip(members,names):
                child = _project(plan["children"][m][1], [n], {n})
                children.setdefault(n,{})[m] = (window, child)
        else:
            if not parents or any(set(slots.get(n,{n})) != set(bodies) or
                                  not all(code for _,code in bodies.values())
                                  for n,bodies in children.items()):
                continue
            result[owner] = ("", parents, tuple(children))
            for n,bodies in children.items():
                result[n] = (owner, bodies, ())
    return result


def _loop_members(tree, plan, candidates, observed, counts):
    """Count source writers once while checking every emitted loop index."""
    from .globals import extent
    constants = {name:int(value) for name,value in tree["intConstants"]
                 if value.isascii() and value.isdecimal() and len(value)<10}
    leaves = dict(_integer_leaves(tree, candidates))
    for owner, (groups, extra) in plan.get("loopFamilies", {}).items():
        if owner not in plan["dialogs"] or not groups or any(not 0 <= lo < hi <= 512 for _,lo,hi in groups):
            continue
        members = [name+"[]" for axes,_,_ in groups for name in axes] + extra
        if any(name not in leaves or counts[name]!=1 or observed[name]!="Control" for name in members):
            continue
        if any(leaves[name] for name in extra):
            continue
        dimensions = [(leaves[name+"[]"],hi) for axes,_,hi in groups for name in axes]
        if all(len(dims)==1 and (extent([t.text for t in tokens(dims[0])],constants) or 0)>=end
               for dims,end in dimensions):
            yield owner, members


def scalar_families(source, tree, observed, others, labels=None, delayed=None, links=None, equivalent=None, *, borrowed=(), loop_children=None, loop_payloads=None):
    borrowed = set(borrowed).intersection(tree["widgets"].get("borrowedOnly", ()))
    if borrowed:
        facts = dict(tree["widgets"])
        facts["unsafeScalar"] = set(facts["unsafeScalar"]) - borrowed
        tree = dict(tree, widgets=facts)
    counts = Counter(name for name, _, _ in tree["widgets"]["registrations"])
    anchors = {key: count for key, count in tree["widgets"].get("relativeOnly", ())
               if links is not None and observed.get(key) == "Dialog"}
    if anchors and any("DialogSetPositionRelative" in text and any(
            fn == "DialogSetPositionRelative" for _, _, fn in index(text)["functions"])
            for text in others):
        anchors.clear()
    if anchors:
        # Keep the original escape facts immutable for all other analyses.
        widgets = dict(tree["widgets"])
        widgets["unsafeScalar"] = set(widgets["unsafeScalar"]) - anchors.keys()
        tree = dict(tree, widgets=widgets)
    escaped = set(tree["widgets"]["unsafeScalar"])
    candidates = {name for name in observed if counts[name]>=1 and ("[" in name or counts[name]==1)
                  and name not in escaped and name.split(".")[0].split("[")[0] not in escaped
                  and not any(name.split(".")[0].split("[")[0] in text for text in others)}
    # Repeated claims must refer to a plain integer global throughout the include.
    eligible = {name for name, kind, dims, _ in tree["state"]["globals"]
                if kind=="int" and not dims and counts[name]>1 and name in observed
                and name not in escaped and not any(name in text for text in others)}
    if not any(observed[name]=="Dialog" for name in candidates | eligible):
        return {}
    vm, _ = _worker_parser()
    fields = _record_handles(tree, candidates)
    slots = _fixed_slots(tree,candidates,counts,observed)
    for targets in slots.values():
        fields.extend(sorted(targets))
    from .list_plan import list_prefixes
    lists = list_prefixes(tree, candidates, "\n".join(others))
    plan = json.loads(vm.get("umsDialogBuilders")(
        _parser_input(source), True, json.dumps(fields), True, "[]", False, False,
        json.dumps(sorted(anchors.keys() & candidates)), "[]", json.dumps(lists)))
    from .registered_effects import worker_profiles
    worker_rows = worker_profiles(tree["widgets"], others) if borrowed else {}
    result = _indexed_families(plan, slots, observed, candidates - borrowed)
    repeated = set()
    for owner, count, recipe, children in plan.get("repeated", ()):
        members = tuple(key for key, _ in children)
        if observed.get(owner)!="Dialog" or any(observed.get(key)!="Control" for key in members):
            continue
        if any(key not in eligible or counts[key]!=count for key in (owner,*members)):
            continue
        # Validate a single reconstructed family, but stamp every source site.
        body = _project(recipe, [owner,*members])
        repairs = {key:_project(fragment,[key]) for key,fragment in children}
        if body and all(repairs.values()):
            repeated.add(owner)
            if equivalent is not None:
                # Recovery compared every constructor, child list and setter.
                # Preserve the count so a missing registration invalidates it.
                equivalent[owner] = count
            result[owner] = ("",body,members)
            for key, fragment in repairs.items():
                result[key] = (owner,fragment,())
    if loop_children is not None and loop_payloads is not None and plan.get("genericEvents") and plan.get("journalRows"):
        _journal_rows(tree, plan, candidates - borrowed, counts, observed, loop_payloads)
    registered = dict(plan.get("registered", {}))
    if plan.get("loopFamilies"):
        registered.update(_loop_members(tree, plan, candidates, observed, counts))
    for owner, members in registered.items():
        if owner not in candidates or owner not in plan["dialogs"] or observed[owner]!="Dialog":
            continue
        exact = set(members)
        members = [shape(child) for child in members]
        if any(counts[child]!=count for child,count in Counter(members).items()):
            continue
        if any(child not in candidates or observed[child]!="Control" for child in members):
            continue
        indexed = {}
        for name in sorted(set(members).intersection(slots)):
            if not set(slots[name]).issubset(exact):
                continue
            bodies = {}
            for target in sorted(slots[name]):
                parent,recipe = plan["children"].get(target,("",""))
                if parent==owner:
                    child = _project(recipe,[name],{name})
                    if child:
                        bodies[target]=child
            if len(bodies)==len(slots[name]):
                indexed[name]=bodies
        if borrowed.intersection(members) and (owner not in plan.get("loopFamilies", {}) or borrowed.intersection(indexed)):
            continue
        family = _project(plan["dialogs"][owner], [owner, *members], indexed,
                          bounded_loop=owner in plan.get("loopFamilies", {}), borrowed=borrowed)
        if not family:
            continue
        result[owner] = ("",family,tuple(members))
        if loop_children is not None and owner in plan.get("loopFamilies", {}):
            for name, parent, lo, hi, code in plan.get("loopChildren", ()):
                if parent!=owner or name not in members or name in indexed or (name in borrowed and name not in worker_rows):
                    continue
                body=_project(code,[name],bounded_loop=True)
                if body:
                    loop_children[name]=(parent,lo,hi,body)
        for name,bodies in indexed.items():
            result[name]=(owner,bodies,())
        for child in members:
            parent, recipe = plan["children"].get(child, ("",""))
            if parent == owner:
                body = _project(recipe, [child])
                if body:
                    result[child] = (owner,body,())
    if anchors:
        from .relative_windows import retain_complete_links
        retain_complete_links(result, anchors, plan.get("deferredWindows", ()), links)
    if plan.get("genericEvents"):
        # The window may have multiple equivalent constructors while a
        # detached child has just one writer. Its own exact site set is
        # checked separately and never added to the window constructor.
        single = {name for name, kind, dims, _ in tree["state"]["globals"]
                  if kind == "int" and not dims and name in candidates and counts[name] == 1}
        _repeated_children(tree["widgets"], result, repeated, eligible | single, observed, delayed)
        _delayed_children(tree, result, candidates, observed, slots, counts, delayed)
        if loop_children is not None:
            _detached_rows(tree, plan, result, candidates - borrowed, observed, counts, loop_children)
            if plan.get("layerRows"):
                from .layer_rows import layered_rows
                layered_rows(tree, plan["layerRows"], candidates - borrowed, observed, counts, result, loop_children)
    if labels is not None:
        for field, owner in plan.get("inheritedLabels", {}).items():
            if (owner in result and field in result and result[field][0]==owner
                    and result[owner][2]==(field,)):
                labels[field]=owner
    return result


def _journal_rows(tree, plan, candidates, counts, observed, payloads):
    """Reuse the normal loop factory, including the original index-major order."""
    from .registered_effects import isolated_effects
    from ..verification.graph_controls import covered_operations
    effects = isolated_effects(tree["widgets"], [])
    order = {name:i for i,(name,*_) in enumerate(tree["state"]["globals"])}
    for owner, prefix, low, high, rows in plan["journalRows"]:
        if (owner not in candidates or counts[owner] != 1 or observed[owner] != "Dialog"
                or owner in plan["dialogs"] or owner in plan.get("registered", {})):
            continue
        members = [name for name, _ in rows]
        if len(set(members)) != len(rows) or "i0" in members or owner == "i0":
            continue
        if any(order.get(field, -1) <= order.get(owner, len(order)) for field in members):
            continue
        fragments = []
        markers = {}
        for field, call in rows:
            name = field + "[]"
            kind = "Image" if "@artwork" in call else "Label"
            if name not in effects or name not in candidates:
                break
            native, writes, baseline = effects[name]
            allowed = covered_operations(kind, ["libNtve_gf_CreateDialogItem"+kind], baseline)
            if native != "c_triggerControlType"+kind or not set(writes) <= allowed:
                break
            markers[field+"[i0]"] = "@artwork" if kind == "Image" else "@caption"
            key = binding_key(field+"[i0]", "Control")
            slot = f'"{key}"+"_"+IntToString(i0)'
            ctor = call.replace("@artwork", f"UMSL48_Artwork({slot})").replace(
                "@caption", f"UMSL48_Caption({slot})")
            fragments.append((name, owner, low, high, ctor + " " + field + "[i0]=DialogControlLastCreated();"))
        else:
            body = " ".join(row[-1] for row in fragments)
            plan["dialogs"][owner] = f"int i0; {prefix} for(i0={low};i0<{high};i0+=1){{ {body} }}"
            plan["loopFamilies"][owner] = ([[members, low, high]], [])
            plan["loopChildren"].extend(fragments)
            payloads.update(markers)


def _detached_rows(tree, plan, result, candidates, observed, counts, repairs):
    """Attach independent indexed repairs without creating future cells on parent replay."""
    from .globals import extent
    dimensions = dict(_integer_leaves(tree, candidates))
    constants = {key: int(value) for key, value in tree["intConstants"]
                 if value.isascii() and value.isdecimal() and len(value) < 10}
    for name, owner, low, high, code in plan.get("detachedRows", ()):
        dims = dimensions.get(name, ())
        if (len(dims) != 1 or observed.get(name) != "Control" or counts[name] != 1
                or owner not in result or name in repairs or name in result
                or not 0 <= low < high <= (extent([t.text for t in tokens(dims[0])], constants) or 0)):
            continue
        parent, initial, members = result[owner]
        if parent or isinstance(initial, dict) or name in members:
            continue
        fragment = _project(code, [name], bounded_loop=True)
        if fragment:
            result[owner] = (parent, initial, (*members, name))
            repairs[name] = (owner, low, high, fragment)


def _repeated_children(facts, result, repeated, eligible, observed, delayed):
    """Late children must not be constructed by a restore before their first claim."""
    if not repeated or delayed is None:
        return
    writes = {}
    for key, kind, pos in facts["registrations"]:
        if key in eligible and kind=="Control":
            writes.setdefault(key, set()).add(pos)
    groups = {}
    for owner, key, pos, recipe in facts.get("explicitChildren", ()):
        if owner in repeated and key in writes and key not in result and observed[key]=="Control":
            groups.setdefault((owner,key,recipe),set()).add(pos)
    for (owner,key,recipe), sites in groups.items():
        if sites != writes[key]:
            continue
        fragment = _project(recipe,[key])
        if fragment:
            parent, initial, members = result[owner]
            result[owner] = (parent, initial, (*members,key))
            result[key] = (owner,fragment,())
            delayed[key] = (owner,(key,))


def _delayed_children(tree, result, candidates, observed, slots, counts, delayed):
    """Attach independent child factories without extending the parent's initial body.

    A load before the wait must leave these controls absent. Match the exact
    registered writer and require all cells of an array to share one owner.
    """
    facts = tree["widgets"]
    registrations = {(name, pos) for name, kind, pos in facts["registrations"] if kind == "Control"}
    available = dict(_integer_leaves(tree, candidates))
    grouped = {}
    for owner, target, pos, recipe in facts.get("delayedChildren", ()):
        name = shape(target)
        if (owner not in result or result[owner][0] or isinstance(result[owner][1], dict)
                or name in result or name not in available or observed.get(name) != "Control"
                or (name, pos) not in registrations):
            continue
        if target != name and target not in slots.get(name, ()):
            continue
        if target == name and available[name]:
            continue
        grouped.setdefault((owner, name), {})[target] = recipe

    for (owner, name), recipes in grouped.items():
        if len(recipes) != counts[name] or set(recipes) != set(slots.get(name, {name})):
            continue
        bodies = {key: _project(recipe, [name], {name} if name in slots else ())
                  for key, recipe in recipes.items()}
        if not all(bodies.values()):
            continue
        parent, initial, members = result[owner]
        if name in members:
            continue
        result[owner] = (parent, initial, (*members, name))
        result[name] = (owner, bodies if name in slots else bodies[name], ())
        if delayed is not None:
            delayed[name] = (owner, tuple(bodies))


def map_record_handles(source, include_names=(), preset_scalars=None):
    """Limit map-side recipes to typed, uniquely assigned record leaves."""
    if (("DialogControlLastCreated" not in source and "DialogLastCreated" not in source)
            or ("struct" not in source and preset_scalars is None)):
        return []
    tree = index(source)
    if tree["errors"]:
        return []
    facts = tree["widgets"]
    counts = Counter(field for field, _, _ in facts["registrations"])
    candidates = {field for field, count in counts.items()
                  if count == 1 and field.split(".", 1)[0] not in include_names}
    if preset_scalars is not None:
        unsafe = set(facts["unsafeScalar"]) | set(facts["invalidWrites"])
        preset_scalars.extend(name for name, kind, dims, _ in tree["state"]["globals"]
                              if not dims and kind=="int" and name in candidates and name not in unsafe)
    return _record_handles(tree, candidates)
