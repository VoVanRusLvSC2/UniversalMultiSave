"""Preserve repeated scalar and indexed dialog/image allocations in draw order."""
from collections import defaultdict

from ..frontend.recovery_ast import index
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..source import shape
from ..templates import galaxy
from . import family_history
from .image_pairs import PAIR_PENDING


PAIR_VERIFIED = ("Paired image history. Ordered generations, vacancy, identity, layout and "
                 "seat properties checked. Fade interpolation approximate.")


def publication(path, axis):
    base = binding_key(path, "Dialog")
    suffix = f'+"_"+IntToString({axis})' if axis else ""
    target = path.replace("[i0]", f"[{axis}]")
    return f'UMSF50_Publish("{base}"{suffix},{target},'


def _sites(handoffs, pairs):
    """Join the source ownership proof to adjacent executable AST publications.

    Only plain local indices are replayable. No evaluation of a selector
    expression is introduced by the previous-handle read.
    """
    tree = index(handoffs.source)
    if tree["errors"] or "UMSF50_Publish" in handoffs.source:
        return
    rows = defaultdict(list)
    for field, role, start, *_ in tree["widgets"]["unprovenGetters"]:
        rows[field, role].append(start)
    stream = list(tokens(handoffs.source))
    offsets = {t.start:i for i,t in enumerate(stream)}
    calls = {a:b for a,b,_,fn,arity in tree["calls"] if fn=="DialogLastCreated" and not arity}
    for path, child in pairs.items():
        parents = rows[shape(path), "Dialog"]
        images = rows[shape(child), "Control"]
        if len(parents)!=1 or len(images)!=1 or parents[0] in handoffs.edits:
            continue
        start = parents[0]
        if start not in calls or start not in offsets or images[0] not in offsets:
            continue
        pos = offsets[start]
        count = len(list(tokens(path)))
        begin = pos-count-1
        if begin<0:
            continue
        lhs = [t.text for t in stream[begin:pos-1]]
        axis = ""
        if "[i0]" in path:
            if "[" not in lhs or lhs[-1]=="[":
                continue
            axis = lhs[lhs.index("[")+1]
            if not axis.isidentifier():
                continue
        target = path.replace("[i0]", f"[{axis}]")
        image = child.replace("[i0]", f"[{axis}]")
        actual = "".join(t.text for t in stream[begin:offsets[images[0]]+4])
        if actual != f"{target}=DialogLastCreated();{image}=DialogControlLastCreated();":
            continue
        yield path, (axis, start, calls[start])


def render(plans):
    """Expand bounded array slots onto the shared chronological replay engine."""
    members, keys, constructors, releases = {}, {}, {}, []
    for owner, (child, count) in sorted(plans.items()):
        for slot in range(count):
            axis = str(slot) if "[i0]" in owner else ""
            suffix = "_"+axis if axis else ""
            panel = owner.replace("[i0]", f"[{axis}]")
            image = child.replace("[i0]", f"[{axis}]")
            members[panel] = [(image,"c_triggerControlTypeImage")]
            base = binding_key(owner,"Dialog")
            keys[panel] = base+suffix
            keys[image] = binding_key(child,"Control")+suffix
            constructors[panel] = f"UMSX_UI{base}({axis})"
            releases.append(galaxy("RetireImagePair50").replace("@key",keys[panel])
                            .replace("@image",keys[image]).replace("@child",image).replace("@owner",panel))
    return releases + family_history.render(members, key_for=lambda path, role:keys[path],
                                           constructors=constructors)


def bind(pairs, rows, handoffs, graph, builders, report, lines, checks):
    if (not handoffs or handoffs.art or handoffs.families or
            graph.family_history or graph.art_history):
        return
    sizes = {path:int(dims[0][1]) if dims else 1 for path,_,dims in rows if path in pairs}
    # The shared dispatcher emits a branch per concrete slot. Large or
    # dynamic arrays need a different dispatcher, never truncate a family.
    if sizes.keys()!=pairs.keys() or not sizes or min(sizes.values())<1 or sum(sizes.values())>64:
        return
    pending = {f"Partial\t{role}\t{path}\t{PAIR_PENDING}"
               for role, paths in (("Dialog",pairs),("Control",pairs.values())) for path in paths}
    indexes = [i for i,row in enumerate(report) if row in pending]
    if len(indexes)!=len(pending) or {report[i] for i in indexes}!=pending:
        return
    sites = dict(_sites(handoffs, pairs))
    if sites.keys()!=pairs.keys():
        return
    from ..verification.window_art import _fingerprint
    from .dialogs import guarded_recipe
    plans = {path:(child,sizes[path]) for path,child in pairs.items()}
    for path,(child,count) in plans.items():
        axis,start,end = sites[path]
        handoffs.edits[start] = end, publication(path,axis)
        handoffs.families.add(path)
        recipe = guarded_recipe(builders[path],binding_key(path,"Dialog"),True)
        digest = _fingerprint([t.text for t in tokens(recipe)])
        report.append(f"PairHistory50\t{path}\t{child}\t{count}\t{axis or '-'}\t{digest}")
    if not any("bool UMSF49_FixedSurface(" in line for line in lines):
        lines.append(galaxy("FixedWindow49"))
    lines.extend(render(plans))
    graph.family_history=True
    checks.append("    if (!UMSF50_FamilyHistory(1)) { return false; }")
    for i in indexes:
        _, role, path, _ = report[i].split("\t")
        report[i] = f"Supported\t{role}\t{path}\t{PAIR_VERIFIED}"
    return sorted(plans.items())
