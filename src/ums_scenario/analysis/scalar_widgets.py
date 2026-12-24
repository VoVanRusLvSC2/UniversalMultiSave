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


def _project(body, required, indexed=()):
    # Parse the emitted fragment afresh. Offsets in the original file need
    # not agree after dropping comments, rewriting fades or moving prefixes.
    code = "void UMSL47_Project() {" + body + "\n}"
    tree = index(code)
    sites = tree["widgets"]["registrations"]
    if tree["errors"] or Counter(x[0] for x in sites) != Counter(required):
        return None
    edits = {start:(end, prefix+"UMSL47_"+code[start:end]+")")
             for start,(end,prefix) in stamp_edits(tree, required, indexed).items()}
    # Array members are bound by the constructor as one family. Record their
    # actual owner without inventing an independent slot factory.
    for field, kind, start in sites:
        if "[" in field and field not in indexed:
            if kind!="Control":
                return None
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
        if before.get(start) not in (";", "{") or not terminator or terminator.text!=";":
            return None
        edits[start] = (terminator.end, 'if ('+code[start:end]+'<=0) { '
                        'DataTableSetString(true,"UMS.VerifyError","Widget constructor failed '
                        +required[0]+'"); return; }')
    for start,(end,replacement) in sorted(edits.items(), reverse=True):
        code = code[:start] + replacement + code[end:]
    return code.partition("{")[2][:-1]


def _record_handles(tree, candidates):
    """Prove non-array int leaves and reject writes or escapes of the containing record."""
    state = tree["state"]
    globals_ = {name: kind for name, kind, dims, _ in state["globals"] if not dims}
    records = {name: {field: kind for field, kind, dims, _ in fields if not dims}
               for name, fields in state["records"]}
    unsafe = set(tree.get("wholeRecords", ())) | set(tree["widgets"]["unsafeScalar"])
    unsafe.update(tree["widgets"]["invalidWrites"])
    verified = []
    for path in sorted(candidates):
        if "." not in path or "[" in path:
            continue
        root, *members = path.split(".")
        kind = globals_.get(root)
        prefix = root
        for member in members:
            if prefix in unsafe or kind not in records:
                break
            kind = records[kind].get(member)
            prefix += "." + member
        else:
            if kind == "int" and path not in unsafe:
                verified.append(path)
    return verified


def _fixed_slots(tree, candidates, counts):
    """Select complete one-dimensional sets of unique literal record slots."""
    state = tree["state"]
    globals_ = {name:kind for name,kind,dims,_ in state["globals"] if not dims}
    sizes = {(kind,field):int(dims[0]) for kind, members in state["records"]
             for field,t,dims,_ in members if t=="int" and len(dims)==1 and
             dims[0].isascii() and dims[0].isdigit() and len(dims[0])<=10}
    sites = {}
    unsafe = set(tree.get("wholeRecords", ())) | set(tree["widgets"]["invalidWrites"])
    for name,slot,_ in tree["widgets"].get("literalSlots", ()):
        if name not in candidates or name.count(".")!=1 or name.count("[")!=1 or not name.endswith("[]"):
            continue
        root,field = name[:-2].split(".")
        size = sizes.get((globals_.get(root),field),0)
        if root in unsafe or name in unsafe or len(slot)>10 or not 0<=int(slot)<size:
            continue
        sites.setdefault(name,set()).add(name[:-2]+"["+slot+"]")
    return {name:slots for name,slots in sites.items() if len(slots)==counts[name]}


def _indexed_families(plan, slots, observed):
    """Require a bijection of literal window and child slots across all writers."""
    result = {}
    for owner, windows in slots.items():
        if observed[owner] != "Dialog":
            continue
        parents, children = {}, {}
        for window in sorted(windows):
            members = plan.get("registered", {}).get(window)
            if not members or window not in plan["dialogs"]:
                break
            suffix = window[window.rindex("["):]
            names = [shape(m) for m in members]
            if len(set(names)) != len(names) or (children and set(names) != set(children)):
                break
            if any(observed.get(n) != "Control" or m not in slots.get(n, ()) or not m.endswith(suffix)
                   or plan["children"].get(m, ("",))[0] != window for m,n in zip(members,names)):
                break
            body = _project(plan["dialogs"][window], [owner,*names], {owner,*names})
            if not body:
                break
            parents[window] = body
            for m,n in zip(members,names):
                children.setdefault(n,{})[m] = _project(plan["children"][m][1], [n], {n})
        else:
            if all(slots[n] == set(bodies) and all(bodies.values()) for n,bodies in children.items()):
                result[owner] = ("", parents, tuple(children))
                for n,bodies in children.items():
                    result[n] = (owner, bodies, ())
    return result


def scalar_families(source, tree, observed, others, labels=None):
    counts = Counter(name for name, _, _ in tree["widgets"]["registrations"])
    escaped = set(tree["widgets"]["unsafeScalar"])
    candidates = {name for name in observed if counts[name]>=1 and ("[" in name or counts[name]==1)
                  and name not in escaped and name.split(".")[0] not in escaped
                  and not any(name.split(".")[0] in text for text in others)}
    if not any(observed[name]=="Dialog" for name in candidates):
        return {}
    vm, _ = _worker_parser()
    fields = _record_handles(tree, candidates)
    slots = _fixed_slots(tree,candidates,counts)
    for targets in slots.values():
        fields.extend(sorted(targets))
    plan = json.loads(vm.get("umsDialogBuilders")(_parser_input(source), True, json.dumps(fields)))
    result = _indexed_families(plan, slots, observed)
    for owner, members in plan.get("registered", {}).items():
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
            if not slots[name].issubset(exact):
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
        family = _project(plan["dialogs"][owner], [owner, *members],indexed)
        if not family:
            continue
        result[owner] = ("",family,tuple(members))
        for name,bodies in indexed.items():
            result[name]=(owner,bodies,())
        for child in members:
            parent, recipe = plan["children"].get(child, ("",""))
            if parent == owner:
                body = _project(recipe, [child])
                if body:
                    result[child] = (owner,body,())
    if labels is not None:
        for field, owner in plan.get("inheritedLabels", {}).items():
            if (owner in result and field in result and result[field][0]==owner
                    and result[owner][2]==(field,)):
                labels[field]=owner
    return result


def map_record_handles(source, include_names=(), preset_scalars=None):
    """Limit map-side recipes to typed, uniquely assigned record leaves."""
    if "DialogControlLastCreated" not in source or ("struct" not in source and preset_scalars is None):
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
