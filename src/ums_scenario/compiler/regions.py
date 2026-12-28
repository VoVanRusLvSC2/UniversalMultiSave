"""Persistent keys for placed regions and immutable startup bindings."""
from xml.etree import ElementTree
from ..templates import galaxy


def pending_verdicts(report, candidates):
    """Resolve keys after trigger dispatch has removed its original verdicts.

    Retaining indices from field discovery lets unrelated report edits silently
    redirect a region upgrade to its neighbour. Both region passes below only
    replace identified verdicts in place and append their own evidence.
    """
    if not candidates:
        return {}
    indices = {}
    for i, row in enumerate(report):
        if not row.startswith("Partial\tregion\t"):
            continue
        name = row.split("\t", 3)[2]
        if name not in candidates:
            continue
        if name in indices:
            raise ValueError(f"Duplicate pending region verdict for {name}")
        indices[name] = i
    missing = candidates.difference(indices)
    if missing:
        raise ValueError(f"Missing pending region verdict for {min(missing)}")
    return indices


def placed_regions(folder):
    file = folder / "Regions"
    if not file.is_file():
        return ()
    try:
        records = ElementTree.parse(file).findall("region")
        ids = tuple(sorted(int(r.attrib["id"]) for r in records))
    except (ElementTree.ParseError, KeyError, ValueError):
        return ()
    if len(set(ids)) != len(ids) or any(i < 0 or i > 2147483645 for i in ids):
        return ()
    return ids


def placed_region_names(folder, ids):
    """Only unambiguous editor labels from the same verified ID set."""
    if not ids:
        return ()
    from collections import Counter
    try:
        records = ElementTree.parse(folder / "Regions").findall("region")
        if tuple(sorted(int(r.attrib["id"]) for r in records)) != ids:
            return ()
    except (OSError, ElementTree.ParseError, KeyError, ValueError):
        return ()
    labels = [r.find("name").get("value", "")
              for r in records if r.find("name") is not None]
    counts = Counter(name.strip().casefold() for name in labels)
    return tuple(sorted(name for name in labels if name and name.strip() == name
                        and counts[name.casefold()] == 1))


def placed_points(folder, tag="ObjectPoint"):
    """Object IDs are independent of editor display labels and coordinates."""
    path = folder / "Objects"
    if not path.is_file():
        return ()
    try:
        ids = tuple(int(node.attrib["Id"]) for _, node in ElementTree.iterparse(path)
                    if node.tag == tag)
    except (ElementTree.ParseError, KeyError, OSError, ValueError):
        return ()
    if len(set(ids)) != len(ids) or any(i < 0 or i > 2147483647 for i in ids):
        return ()
    return tuple(sorted(ids))


def _decoder(ids, indent="    "):
    """Bound the lookup cost without accepting holes in the placed-ID manifest."""
    if len(ids) <= 6:
        return "\n".join(f"{indent}if (key=={i+2}) {{ return RegionFromId({i}); }}" for i in ids)
    mid = len(ids) // 2
    return "\n".join((
        f"{indent}if (key<{ids[mid]+2}) {{",
        _decoder(ids[:mid], indent + "    "),
        f"{indent}}} else {{",
        _decoder(ids[mid:], indent + "    "),
        f"{indent}}}",
    ))


def region_codes(ids, startup):
    ids = sorted(set(ids))
    used = {i+2 for i in ids}
    candidate = 2147483647
    for path, recipe in startup:
        while candidate in used:
            candidate -= 1
        if candidate < 2:
            raise ValueError("No free startup region key")
        yield path,recipe,candidate
        candidate -= 1


def region_address(path):
    from ..presentation import binding_key
    base, bracket, tail = path.partition("[")
    if bracket and tail.endswith("]") and tail[:-1].isdecimal():
        return binding_key(base+"[i0]", "region")+"_"+tail[:-1]
    return binding_key(path, "region")


def _region_keys(ids, startup=()):
    ids=sorted(set(ids))
    enc, dec, pending = [], [], []
    for path,recipe,candidate in region_codes(ids,startup):
        if isinstance(recipe,str) and recipe.startswith("Batch49:"):
            address=region_address(path)
            pending.append(f'if (key=={candidate}) {{ return UMS_LoadInt("{address}")==key; }}')
        enc.append(f"    if (area=={path}) {{ return {candidate}; }}")
        dec.append(f"    if (key=={candidate}) {{ return {path}; }}")
    enc.extend(f"    if (area==RegionFromId({i})) {{ return {i+2}; }}" for i in ids)
    dec.append(_decoder(ids))
    return (galaxy("RegionKeys").replace("@checkDynamic", "@checkDynamic"+" ".join(pending)).replace("@regionKeys", "\n".join(enc))
            .replace("@regionValues", "\n".join(dec)))


def region_runtime(ids, startup=()):
    return (galaxy("DynamicRegions").replace("@state", "uw47")
            + galaxy("WaitRegionSession")
            + _region_keys(ids, startup).replace("@checkDynamic", galaxy("WaitRegionCheck"))
            + galaxy("WaitRegions"))


def field_regions(ids, startup=()):
    shared = _region_keys(ids, startup).replace("@checkDynamic", "").replace("UMSW_", "UMSF47_").replace("uwRecentRegionKey","uf47RecentRegionKey").replace("uwRegionCursor","uf47RegionCursor")
    return (galaxy("DynamicRegions").replace("@state","ums47")
            + galaxy("WaitRegionSession").replace("uw47SameBankSession", "ums47SameBankSession")
            + shared + galaxy("FieldRegions"))


def local_shapes(declarations, initial, actions, data, readers=(), shape_inputs=None):
    """Prove geometry-only use before dropping a live region reference."""
    import json
    from ..frontend.recovery_ast import _parser_input, _worker_parser

    names = [name for kind, name in data if kind == "region" and name.isidentifier()]
    if not names or (not shape_inputs and "RegionCircle" not in actions and "RegionRect" not in actions):
        return {}
    source = "\n".join(("bool ShapeWorker(){", declarations, initial, actions, "}"))
    vm, _ = _worker_parser()
    return json.loads(vm.get("umsLocalShapes")(_parser_input(source), json.dumps(names),
                                                json.dumps(sorted(readers)), json.dumps(shape_inputs or {})))


def region_diagnostics(path, source, tree, ids, names):
    """Report unproven literal lookups without changing map code or its listeners."""
    if tree["errors"] or not ids:
        return ""
    local = {fn[2] for fn in tree["functions"]}
    available = {"RegionFromName":set(names), "RegionFromId":set(ids)}
    rows = []
    for owner, line, name, literal, *listener in tree.get("regionLookups", ()):
        if name in local:
            continue
        key = int(literal) if name=="RegionFromId" else literal[1:-1]
        if key in available[name]:
            continue
        function = tree["functions"][owner][2] if isinstance(owner,int) and 0<=owner<len(tree["functions"]) else "<global>"
        detail = "no unique exact label" if name=="RegionFromName" else "no matching ID"
        call = (name+"("+literal+")").replace("\t"," ").replace("\n"," ").replace("\r"," ")
        binding = f" Listener {listener[0]}." if listener and "TriggerAddEventUnitRegion" not in local else ""
        rows.append(f"RegionLookupUnproven\t{path}:{line}\t{function}\t{call} has {detail} in Regions.{binding} Original call retained.\n")
    return "".join(rows)


def startup_event_diagnostics(path, source, tree):
    """Report event arguments captured before an event context is proven."""
    import json
    from ..frontend.recovery_ast import _parser_input, _worker_parser

    if tree["errors"] or "InitMap" not in source:
        return ""
    local = {fn[2] for fn in tree["functions"]}
    listeners = {}
    getters = []
    for start, end, owner, name, arity in tree["calls"]:
        if name in local or not isinstance(owner, int) or not 0 <= owner < len(tree["functions"]):
            continue
        if name.startswith("TriggerAddEvent"):
            listeners.setdefault(owner, []).append((start, end, name))
        elif arity == 0 and name in {"EventUnit", "EventPlayer", "EventDialogControl", "EventTimer", "EventKeyPressed"}:
            getters.append((start, end, owner, name))
    candidates = [(start, owner, registration, name)
                  for start, end, owner, name in getters
                  for left, right, registration in listeners.get(owner, ())
                  if left < start and end < right]
    if not candidates:
        return ""
    vm, _ = _worker_parser()
    startup = set(json.loads(vm.get("umsStartupChain")(_parser_input(source), "InitMap")))
    rows = []
    for start, owner, registration, name in sorted(candidates):
        function = tree["functions"][owner][2]
        if function in startup:
            line = source.count("\n", 0, start) + 1
            rows.append(f"StartupEventContext\t{path}\tline {line}\t{function} calls {registration} "
                        f"with {name}() during InitMap. Event context unproven. Original registration preserved.\n")
    return "".join(rows)


def region_motion_ids(sources, ids):
    """Unknown target aliases require all placed identities, including dormant ones."""
    if not ids:
        return ()
    from ..frontend.recovery_ast import moved_regions
    targets=set()
    names = {"RegionAttachToUnit", "RegionSetCenter", "RegionSetOffset"}
    for src in sources:
        if not any(name in src for name in names):
            continue
        direct=moved_regions(src)
        if direct is None:
            return tuple(sorted(set(ids)))
        targets.update(direct)
    return tuple(sorted(targets.intersection(ids)))


def motion_runtime(ids):
    """Compress contiguous manifest ranges without resolving absent region IDs."""
    from itertools import groupby
    rules = []
    for delta, entries in groupby(enumerate(ids), lambda pair: pair[1]-pair[0]):
        last = list(entries)[-1][0]
        rules.append(f"    if (slot<={last}) {{ return slot+{delta}; }}")
    return galaxy("PlacedMotion").replace("@ids", "\n".join(rules)).replace("@count", str(len(ids)))


def argument_guard(phase, field, codes):
    """The owner restores geometry. A forwarded reference carries identity only."""
    read = f"UMSF47_RegionKey({field})" if phase == "Save" else "UMS_LoadInt(k)"
    condition = " || ".join(f"{read}=={n}" for n in (1,*codes))
    return galaxy("RegionArgument"+phase+"49").strip().replace("@valid", condition).replace("@field", field)


def field_shapes(lines, geometries, area_slots, scripts):
    """Emit the shared shape primitives once and a lookup for each qualified family."""
    from ..presentation import binding_key
    from .scope_areas import render
    if geometries:
        lines.append(galaxy("WaitShapes").replace("UMSW_","UMSF47_").replace("wait geometry","field geometry"))
        lines.append(galaxy("PrivateRegion"))
        if area_slots:
            lines.append(galaxy("ShapeFamily50").replace("@capacity",str(area_slots)))
        for path, form in sorted(geometries.items()):
            if form.startswith("Scope50:"):
                lines.append(render(path, form.removeprefix("Scope50:")))
            if form.startswith("MixedRect49:"):
                from .rectangle_sites import render as rectangle
                ids = tuple(map(int,form.partition(":")[2].split(",")))
                lines.append(rectangle(binding_key(path,"region"),ids,path in scripts.rectangle_candidates))
            if form.startswith("Union49:"):
                base, extension = form.removeprefix("Union49:").split("|")
                lines.append(galaxy("UnionRegion49").replace("@key",binding_key(path,"region"))
                             .replace("@base",base).replace("@extension",extension))
        if any(form.endswith("Attached") for form in geometries.values()):
            lines.append(galaxy("AttachedRegion"))
