"""Retire only complete, unaliased dialog families proven by the Recovery AST."""

from ..native import core
from ..templates import galaxy


def retirement(lines, report, private, children, include_names, *, cell_keys=None, indexed=False):
    owners, code, notes = core.retire_dialogs(
        private, set(children), set(include_names), cell_keys or {}, indexed
    )
    lines.extend(code)
    report.extend(notes)
    return owners


def observed_families(recipes, observed, report, borrowed=()):
    """Emit the parent first, and bind children only inside this family."""
    from ..source import shape
    compiled = {}
    registered = {shape(name) for name in observed}
    for owner, (parent, body, members) in recipes.items():
        if parent or owner not in registered or not registered.issuperset(members):
            continue
        if isinstance(body, dict):
            for window, code in body.items():
                compiled[window] = ("",code)
            for child in members:
                for target, (window, code) in recipes[child][1].items():
                    if window not in body:
                        raise ValueError(f"Unknown indexed owner {window} for {target}")
                    compiled[target] = (window,code)
            continue
        compiled[owner] = ("",body)
        for child in members:
            if child in borrowed:
                report.append(f"BorrowedReplay49\tControl\t{child.replace('[]','[i0]')}\t{owner}")
            if child in recipes and recipes[child][0]==owner:
                body=recipes[child][1]
                if isinstance(body,dict):
                    for target,code in body.items():
                        compiled[target]=(owner,code)
                else:
                    compiled[child] = (owner,body)
    for name, (parent, _) in compiled.items():
        kind = "Control" if parent else "Dialog"
        report.append(f"ScalarWidgetFactory\t{kind}\t{name}\tGeneration-checked UI projection from an editable include.")
    return compiled


def complete_row_recipes(rows, scripts, observed, conflicts):
    """A parent cannot read bank-backed arguments without every child guard."""
    from ..source import shape
    recipes = scripts.scalar_widgets
    available = loop_repairs(rows, scripts, recipes, observed, conflicts)
    missing = {shape(path) for path in scripts.loop_payloads if path not in available}
    from ..analysis.layer_rows import LayerSlots
    for name, (_, _, _, args) in scripts.loop_children.items():
        if isinstance(args, LayerSlots) and name not in {shape(p) for p in available}:
            missing.add(name)
    if not missing:
        return recipes
    return {owner: recipe for owner, recipe in recipes.items()
            if not missing.intersection(recipe[2])}


def loop_repairs(rows, scripts, scalar, observed, conflicts):
    """Retain the original dynamic claim key for each bounded array cell."""
    from ..source import shape
    result = {}
    ready = {p for p,kind,_ in rows if kind=="Dialog" and p in scalar and not scalar[p][0]}
    for path,kind,dims in rows:
        key=shape(path)
        if (kind!="Control" or path not in observed or key not in scripts.loop_children
                or (key not in scripts.direct_claims and not (
                    key in scripts.borrowed_controls and key in scripts.registered_effects))):
            continue
        parent,lo,hi,body=scripts.loop_children[key]
        from ..analysis.layer_rows import LayerSlots
        if isinstance(body, LayerSlots):
            if not body.valid(dims, hi):
                continue
        elif len(dims)!=1 or not path.endswith("[i0]"):
            continue
        if (parent not in ready or "[" in parent or not 0<=lo<hi<=int(dims[0][1])
                or key not in scripts.scalar_widgets[parent][2]
                or any(name.split(".")[0].split("[")[0] in conflicts for name in (path,parent))):
            continue
        result[path]=(parent,lo,hi,body)
    return result


def guarded_recipe(body, identity, release_pair=False):
    """Stop failed native constructors before replaying setters on stale handles."""
    import json
    from ..analysis.scalar_widgets import _CREATORS
    from ..frontend.recovery_ast import _parser_input, _worker_parser

    vm, _ = _worker_parser()
    from ..analysis.actions import SCRIPT_ACTIONS
    names = _CREATORS | {"UMSX_"+name for name in _CREATORS if name in SCRIPT_ACTIONS}
    guarded = vm.get("umsGuardDialogRecipe")(_parser_input(body), identity, json.dumps(sorted(names)), release_pair)
    if guarded is None:
        raise ValueError(f"Recovery rejected dialog projection {identity}")
    return guarded


def expand_fixed_controls(rows, observed, compiled):
    """Specialize only written cells. Keep the compact loop for any gaps."""
    from ..source import shape
    slots={}
    for key in compiled:
        if "[" in key:
            slots.setdefault(shape(key),[]).append(int(key.rsplit("[",1)[1][:-1]))
    fallback={}
    if not slots:
        return rows,fallback
    result=[]
    for path,kind,dims in rows:
        if path not in observed or shape(path) not in slots:
            result.append((path,kind,dims))
            continue
        indices=sorted(slots[shape(path)])
        if kind not in ("Dialog","Control") or len(dims)!=1 or not path.endswith("[i0]") or indices[-1]>=int(dims[0][1]):
            raise ValueError(f"Unresolved indexed UI binding {path}")
        for slot in indices:
            concrete=path[:-4]+f"[{slot}]"
            result.append((concrete,kind,[]))
            observed.add(concrete)
        if len(indices)<int(dims[0][1]):
            result.append((path,kind,dims))
            fallback[path]=" && ".join(f"i0!={slot}" for slot in indices)
    return result,fallback


def label_resets(lines, staged, panels):
    """Emit after child constructors and before the ordinary per-seat pass."""
    owners, code = core.reset_labels(staged, panels)
    lines.extend(code)
    return owners


def retains_dialog(code, tree):
    """Match the single actual function body, not a quoted template or comment."""
    bodies = [code[start:end] for start,end,name in tree["functions"] if name=="UMSL47_HideDialog"]
    return bodies == [galaxy("RetainDialog").strip().removeprefix("void ")]


def project_families(code, flag_controls=None, flag_panels=None, staged_images=None, include_names=(), presets=None, slots=None, local_panels=None, copies=None, seat_candidates=None, split_children=None, closed_windows=None, selector_windows=None, art_windows=None, conditional=None, retained=None, scroll=None, *, inputs=None):
    """Project only owned UI operations from Recovery statement trees."""
    if "DialogCreate" not in code:
        return {}, {}, {}
    import json
    from ..frontend.recovery_ast import _parser_input, _worker_parser

    vm, _ = _worker_parser()
    from ..analysis.scalar_widgets import map_record_handles
    scalars = []
    fields = map_record_handles(code, include_names, scalars)
    prefixes = {}
    if "DialogControlAddItem" in code:
        from ..analysis.list_plan import list_prefixes
        from ..frontend.recovery_ast import index
        prefixes = list_prefixes(index(code), {*scalars, *fields}, include_names)
    projection = json.loads(vm.get("umsDialogBuilders")(_parser_input(code), True, json.dumps(fields),
                                                       False, json.dumps(scalars), False, copies is not None,
                                                       "[]", json.dumps(sorted(include_names)), json.dumps(prefixes),
                                                       json.dumps(scroll or {})))
    if retained is not None:
        candidates = projection.get("retainedWindows", {})
        # Sentinel-only families never invoke the destroy-to-hide helper.
        # Their proof also applies in a map without that generated function.
        if "c_invalidDialogId" not in include_names:
            retained.update((path, row) for path, row in candidates.items() if row[3:] == ["presence"])
        if galaxy("RetainDialog").strip() in code:
            from ..frontend.recovery_ast import index
            if retains_dialog(code,index(code)):
                retained.update((path, row) for path, row in candidates.items() if len(row)==3)
    if conditional is not None:
        conditional.update(projection.get("conditionalWindows", {}))
        if scroll and galaxy("RetainDialog").strip() in code:
            from ..frontend.recovery_ast import index
            if retains_dialog(code,index(code)):
                conditional.update(projection.get("scrollWindows", {}))
    if selector_windows is not None:
        selector_windows.update(projection.get("selectorWindows", {}))
    if closed_windows is not None:
        closed_windows.update(projection.get("closedWindows", {}))
    if art_windows is not None:
        # Static artwork has no independently addressable children.
        art_windows.update(projection.get("artPrivate", {}))
    if split_children is not None:
        split_children.update(projection.get("splitChildren", {}))
    if seat_candidates is not None:
        seat_candidates.extend(projection.get("playerImages", []))
        seat_candidates.extend([*plan, "history"] for plan in projection.get("playerHistory", []))
    if copies is not None:
        copies.update(projection.get("copiedControls", {}))
    for key, spec in projection.get("presets", {}).items():
        helper, members, links = spec
        if helper in include_names or any(path.split(".")[0] in include_names for path in [key, *members]):
            projection["dialogs"].pop(key, None)
            for child in members:
                projection["children"].pop(child, None)
        elif presets is not None:
            presets[key] = spec
    if local_panels is not None:
        local_panels.extend(projection.get("localPanels", ()))
    if slots is not None:
        slots.update(projection.get("startupSlots", {}))
    if staged_images is not None:
        staged_images.update(projection.get("stagedImages", {}))
    if flag_panels is not None:
        flag_panels.update(projection.get("flagPanels", {}))
    if flag_controls is not None:
        flag_controls.update(projection.get("flagControls", {}))
    if inputs is not None:
        inputs.update((key, site) for key, site in projection.get("windowInputs", {}).items()
                      if key in projection.get("dialogs", {}))
    return projection.get("dialogs", {}), projection.get("children", {}), projection.get("privateDialogs", {})


def bind_presets(rows, presets, builders, children, blocked, report):
    """Keep the original constructor order and reject incomplete families as a unit."""
    types = {path: kind for path, kind, dims in rows if not dims}
    sites = []
    for owner, (helper, members, links) in sorted(presets.items()):
        if (owner not in builders or types.get(owner) != "Dialog" or owner in blocked
                or any(types.get(c) != "Control" or c in blocked or c not in children
                       or children[c][0] != owner for c in members)):
            builders.pop(owner, None)
            for c in members:
                children.pop(c, None)
            continue
        sites.append((owner, helper, builders[owner], [(c, children[c][1]) for c in members], links))
        report.append("\t".join(("WindowPreset", owner, helper, ",".join(members),
                                  ",".join(a+">"+b for a,b in links) or "-")))
    return sites


def inherited_labels(scripts, scalar, checks, report):
    labels, guards, notes = core.inherited_labels(scripts.inherited_labels, scalar)
    checks.extend(guards)
    report.extend(notes)
    return labels


def emit_constructors(lines, report, children, builders, eligible, paired):
    core.dialog_constructors(lines, report, children, builders, eligible, paired, guarded_recipe)


def dialog_templates(code):
    return dialog_projection(code)[0]


def dialog_projection(code):
    return project_families(code)[:2]


def field_names(scripts, code):
    labels = core.field_labels(scripts.roots, code)
    return set(labels), labels
