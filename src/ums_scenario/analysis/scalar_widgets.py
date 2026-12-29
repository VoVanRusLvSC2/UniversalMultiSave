"""Generation-checked UI projections from a single editable include."""
from collections import Counter
import json

from ..frontend.recovery_ast import _parser_input, _worker_parser, index
from ..native import core
from ..presentation import binding_key
from ..source import shape
from .widget_handles import handle_dimensions, map_records, record_handles


def _project(body, required, indexed=(), *, bounded_loop=False, borrowed=(), layered=False):
    return core.project_widgets(body, required, indexed, bounded_loop, borrowed, layered, index)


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
    dimensions = handle_dimensions(tree, candidates)
    fields = record_handles(dimensions.items())
    slots = core.fixed_widget_slots(tree["widgets"], dimensions, counts, observed)
    for targets in slots.values():
        fields.extend(sorted(targets))
    from .list_plan import list_prefixes
    lists = list_prefixes(tree, candidates, "\n".join(others))
    plan = json.loads(vm.get("umsDialogBuilders")(
        _parser_input(source), True, json.dumps(fields), True, "[]", False, False,
        json.dumps(sorted(anchors.keys() & candidates)), "[]", json.dumps(lists)))
    from .registered_effects import worker_profiles
    worker_rows = worker_profiles(tree["widgets"], others) if borrowed else {}
    if loop_children is not None and loop_payloads is not None and plan.get("genericEvents") and plan.get("journalRows"):
        _journal_rows(tree, plan, candidates - borrowed, counts, observed, loop_payloads)
    registered = dict(plan.get("registered", {}))
    if plan.get("loopFamilies"):
        registered.update(core.widget_loop_members(plan, dimensions, observed, counts))
    scope = dict(counts=counts, observed=observed, eligible=eligible, candidates=candidates,
                 borrowed=borrowed, workers=worker_rows)
    result, repeated = core.widget_families(plan, registered, slots, scope, (equivalent, loop_children), index)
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
        _delayed_children(tree, result, dimensions, observed, slots, counts, delayed)
        if loop_children is not None:
            # Detached factories cannot acquire a borrowed worker handle.
            owned = {k: v for k, v in dimensions.items() if k not in borrowed} if borrowed else dimensions
            _detached_rows(plan, result, owned, observed, counts, loop_children)
            if plan.get("layerRows"):
                from .layer_rows import layered_rows
                layered_rows(tree, plan["layerRows"], owned, observed, counts, result, loop_children)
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


def _detached_rows(plan, result, dimensions, observed, counts, repairs):
    """Attach independent indexed repairs without creating future cells on parent replay."""
    for name, owner, low, high, code in plan.get("detachedRows", ()):
        dims = dimensions.get(name, ())
        if (len(dims) != 1 or observed.get(name) != "Control" or counts[name] != 1
                or owner not in result or name in repairs or name in result
                or not 0 <= low < high <= dims[0]):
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


def _delayed_children(tree, result, dimensions, observed, slots, counts, delayed):
    """Attach independent child factories without extending the parent's initial body.

    A load before the wait must leave these controls absent. Match the exact
    registered writer and require all cells of an array to share one owner.
    """
    facts = tree["widgets"]
    registrations = {(name, pos) for name, kind, pos in facts["registrations"] if kind == "Control"}
    grouped = {}
    for owner, target, pos, recipe in facts.get("delayedChildren", ()):
        name = shape(target)
        if (owner not in result or result[owner][0] or isinstance(result[owner][1], dict)
                or name in result or name not in dimensions or observed.get(name) != "Control"
                or (name, pos) not in registrations):
            continue
        if target != name and target not in slots.get(name, ()):
            continue
        if target == name and dimensions[name]:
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
    return map_records(tree, candidates)
