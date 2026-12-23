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


def stamp_edits(tree, fields):
    ends = {start:end for start,end,_,name,arity in tree["calls"]
            if name in ("DialogLastCreated", "DialogControlLastCreated") and not arity}
    edits = {}
    for field, kind, start in tree["widgets"]["registrations"]:
        if field in fields and "[" not in field:
            key = binding_key(field, kind)
            edits[start] = (ends[start], f'UMSL47_Claim("{key}",{str(kind=="Control").lower()},')
    return edits


def _project(body, required):
    # Parse the emitted fragment afresh. Offsets in the original file need
    # not agree after dropping comments, rewriting fades or moving prefixes.
    code = "void UMSL47_Project() {" + body + "\n}"
    tree = index(code)
    sites = tree["widgets"]["registrations"]
    if tree["errors"] or Counter(x[0] for x in sites) != Counter(required):
        return None
    edits = {start:(end, prefix+"UMSL47_"+code[start:end]+")")
             for start,(end,prefix) in stamp_edits(tree, required).items()}
    # Array members are bound by the constructor as one family. Record their
    # actual owner without inventing an independent slot factory.
    for field, kind, start in sites:
        if "[" in field:
            if kind!="Control":
                return None
            edits[start] = (start,"UMSL47_")
    # A failed constructor may leave LastCreated pointing to an unrelated ID.
    # Check its result before any setter, getter or claim can touch that ID.
    stream = list(tokens(code))
    before = {b.start:a.text for a,b in zip(stream, stream[1:])}
    after = {a.end:b for a,b in zip(stream, stream[1:])}
    for start,end,_,name,_ in tree["calls"]:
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


def scalar_families(source, tree, observed, others):
    counts = Counter(name for name, _, _ in tree["widgets"]["registrations"])
    escaped = set(tree["widgets"]["unsafeScalar"])
    candidates = {name for name in observed if counts[name]>=1 and ("[" in name or counts[name]==1)
                  and name not in escaped and name.split(".")[0] not in escaped
                  and not any(name.split(".")[0] in text for text in others)}
    if not any(observed[name]=="Dialog" for name in candidates):
        return {}
    vm, _ = _worker_parser()
    fields = _record_handles(tree, candidates)
    plan = json.loads(vm.get("umsDialogBuilders")(_parser_input(source), True, json.dumps(fields)))
    result = {}
    for owner, members in plan.get("registered", {}).items():
        if owner not in candidates or owner not in plan["dialogs"] or observed[owner]!="Dialog":
            continue
        members = [shape(child) for child in members]
        if any(counts[child]!=count for child,count in Counter(members).items()):
            continue
        if any(child not in candidates or observed[child]!="Control" for child in members):
            continue
        family = _project(plan["dialogs"][owner], [owner, *members])
        if not family:
            continue
        result[owner] = ("",family,tuple(members))
        for child in members:
            parent, recipe = plan["children"].get(child, ("",""))
            if parent == owner:
                body = _project(recipe, [child])
                if body:
                    result[child] = (owner,body,())
    return result
