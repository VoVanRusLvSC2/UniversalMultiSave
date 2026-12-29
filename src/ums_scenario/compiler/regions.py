"""Persistent keys for placed regions and immutable startup bindings."""
from ..templates import galaxy
from ..native import core


pending_verdicts = core.pending_verdicts


def placed_manifest(folder):
    """Read each editor component once, preserving UMS12 tuple identities."""
    return tuple(map(tuple, core.placed_manifest(folder)))


def placed_regions(folder):
    return tuple(core.placed_regions(folder)[0])


def placed_region_names(folder, ids):
    if not ids:
        return ()
    actual, names = core.placed_regions(folder)
    return tuple(names) if tuple(actual) == ids else ()


def placed_points(folder, tag="ObjectPoint"):
    return tuple(core.placed_points(folder, tag))


region_codes = core.region_codes
region_address = core.region_address


def _region_keys(ids, startup=()):
    return core.region_code(ids, startup, "keys")


def region_runtime(ids, startup=()):
    return core.region_code(ids, startup, "waits")


def field_regions(ids, startup=()):
    return core.region_code(ids, startup, "fields")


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


motion_runtime = core.motion_runtime


def argument_guard(phase, field, codes):
    """The owner restores geometry. A forwarded reference carries identity only."""
    read = f"UMSF47_RegionKey({field})" if phase == "Save" else "UMS_LoadInt(k)"
    condition = " || ".join(f"{read}=={n}" for n in (1,*codes))
    return galaxy("RegionArgument"+phase+"49").strip().replace("@valid", condition).replace("@field", field)


def field_shapes(lines, geometries, area_slots, scripts):
    """Emit the shared shape primitives once and a lookup for each qualified family."""
    lines.extend(core.region_helpers(geometries, area_slots, scripts))
