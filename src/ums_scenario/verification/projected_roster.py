"""Cross-check literal child slots against the complete startup recipe."""
from collections import Counter, defaultdict
from hashlib import sha256
import json

from ..parser.lexer import tokens
from ..presentation import binding_key


def _digest(words):
    return sha256(json.dumps(words, separators=(",", ":")).encode()).hexdigest()


def expected(parent, recipe):
    """Fingerprint token boundaries, including checked constructors and anonymous art."""
    key = binding_key(parent, "Dialog")
    words = []
    for stmt in recipe:
        expr = [t.text for t in tokens(stmt)]
        name = expr[0]
        if name.startswith("libNtve_gf_CreateDialogItem") or name=="DialogControlSetVisible":
            expr[0] = "UMSX_"+name
        if name=="DialogCreate" or name.startswith("libNtve_gf_CreateDialogItem"):
            error = f'"Widget constructor failed {key} {name}"'
            words.extend(["if", "(", *expr, "<=", "0", ")", "{", "DataTableSetString",
                          "(", "true", ",", '"UMS.VerifyError"', ",", error, ")", ";", "return", ";", "}"])
        else:
            words.extend([*expr, ";"])
    return _digest(words)


def _matches(parent, slots, rows):
    fields = defaultdict(list)
    kinds = {}
    for field, cell, kind in slots:
        if kind not in ("Image","Label") or kinds.setdefault(field,kind)!=kind or cell in fields[field]:
            return False
        fields[field].append(cell)
    bindings = [r.split("\t") for r in rows if r.startswith("BuilderControl49\tControl\t")]
    if Counter(r[2] for r in bindings if r[3]==parent)!=Counter(fields.keys()):
        return False
    for field, cells in fields.items():
        native = "c_triggerControlType"+kinds[field]
        if not any(r[2:6]==[field,parent,native,"Raw48"] for r in bindings):
            return False
        prefix = f"ProjectedSlots49\tControl\t{field}\t"
        if [r for r in rows if r.startswith(prefix)]!=[prefix+parent+"\t"+",".join(sorted(cells,key=int))]:
            return False
    return bool(fields)


def candidates(facts, graph, builders, supported, report):
    owners = defaultdict(list)
    for path, role, owner in facts["widgetOwners"]:
        if role=="Dialog":
            owners[path].append(owner)
    # The recipe admits only cursor allocations. A separate named allocation
    # or an escaped child means the factory is no longer the full inventory.
    extra = {path for path, _, _, calls, _ in facts["windowEffects"] if calls}
    unbound = {row[0] for row in facts.get("unboundChildren", ())}
    for parent, slots, recipe in facts.get("projectedRosters", ()):
        if (parent not in builders or parent in graph.windows or parent in graph.private_windows
                or "[" in parent or len(owners[parent])!=1 or not owners[parent][0].startswith("#")):
            continue
        if parent in extra or {parent, owners[parent][0]} & unbound:
            continue
        members = list(dict.fromkeys(field for field,_,_ in slots))
        if not set(members)<=supported or not _matches(parent, slots, report):
            continue
        if any(graph.built.get(field,())[1:]!=(parent,"Raw48") for field in members):
            continue
        children = [p for p,role,o in facts["widgetOwners"]
                    if role=="Control" and o in (parent,owners[parent][0])]
        if Counter(children)!=Counter(p.replace("[i0]","[]") for p,_,_ in slots):
            continue
        yield parent, (members, json.dumps(slots,separators=(",",":")), expected(parent,recipe))


def verify_projection(parent, record, csv, body, rows):
    _, role, owner, raw, digest = record.split("\t")
    slots = json.loads(raw)
    if (role!="Dialog" or owner!=parent or list(dict.fromkeys(p for p,_,_ in slots))!=csv.split(",")
            or not _matches(parent, slots, rows) or _digest(body)!=digest):
        raise ValueError("Changed projected window family "+parent)
