"""Map-scoped revealer identities from Recovery call sites. Preserve sparse aliases."""

from ..frontend.recovery_ast import call_sites, anonymous_vision, area_reveals
from ..native import core
from ..source import fields
from .vision_release import verified_sources, verified_whole

HOOKS = frozenset(core.VISION_HOOKS)


def _observe(source, playable=(), durations=()):
    if not durations and not any(fn in source for fn in HOOKS):
        return source
    sites = call_sites(source, HOOKS)
    if sites is None:
        return None
    return core.vision_observe(source, list(map(tuple, sites)), set(playable), list(map(tuple, durations)))


def observe_vision(files,runtime,code,scripts,ids,lifecycle, *, declarations=None, proofs=None, placed=None):
    """Only publish the file, bindings and lifecycle callbacks as a complete plan."""
    registry = core.vision_registry(
        scripts.rows, ids, getattr(scripts, "external_vision", {}),
        fields(declarations) if declarations is not None else None,
    )
    if registry is None:
        return runtime, {}
    paths=[path for path,s in files.items() if "VisRevealer" in s or declarations is not None]
    if not paths:
        paths=[path for path,s in files.items() if "VisRevealArea" in s]
    if len(paths)!=1 or "VisRevealer" in code:
        return runtime,{}
    path=paths[0]
    source=files[path]
    table=bool(call_sites(source+"\n"+runtime,{"DataTableSetRevealer"},exclude_local=True)) if "DataTableSetRevealer" in source+runtime else False
    durations = [area_reveals(part, ids) for part in (source, runtime)]
    if None in durations:
        durations = [[], []]
    timed = any(durations)
    playable = [set(), set()]
    if not registry and not table:
        found = False
        for index, script in enumerate((source, runtime)):
            sites = anonymous_vision(script, ids)
            if sites is None:
                return runtime, {}
            found |= bool(sites)
            playable[index] = {pos for pos, _, name in sites if name=="RegionPlayableMap"}
        if not found and not timed:
            return runtime, {}
    if not table and "DataTableSetRevealer" in source+runtime:
        return runtime,{}
    original = _observe(source, playable[0], durations[0])
    workers = _observe(runtime, playable[1], durations[1])
    if original is None or workers is None:
        return runtime, {}
    if not timed and not any(playable) and "UMSR47_VisRevealerCreate" not in original + workers:
        return runtime, {}

    plan = registry.generate(
        (declarations or "") + source + "\n" + runtime, code,
        (table, timed, any(playable)), getattr(scripts, "mixed_regions", {}),
        proofs or {}, placed or {},
    )
    if plan is None:
        return runtime, {}
    hooks, state, entries, recipes, owners, capture, restore = plan
    if declarations is not None:
        # GUI workers are included immediately before the first trigger.
        files[path] = original
        state = hooks + "\n" + state
    else:
        offset = core.vision_include(original)
        if offset is None:
            return runtime, {}
        files[path] = original[:offset] + "\n" + hooks + "\n" + original[offset:]
    scripts.vision_grids = tuple((path, tuple(axes), sites) for path, axes, sites in entries)
    scripts.vision_recipes = recipes
    lifecycle.capture.extend(capture)
    lifecycle.restore.extend(restore)
    detail = "Tracked revealer owner, region and enabled flag. Explored fog remains engine-owned."
    return state + workers, dict.fromkeys(owners, detail)


def observe_map(files,runtime,code,scripts,ids,lifecycle, *, original=None):
    if (any("VisRevealer" in source for source in files.values()) or
            ("VisRevealerCreate" not in runtime+code and any("VisRevealArea" in s for s in files.values()))):
        # A script-only map lives in an editable include. Use the complete
        # original namespace, then compare it to all lifted code before hooks.
        placed = {}
        if original and "RegionEntireMap" in original and "VisRevealer" not in code:
            placed = verified_whole(original, scripts.rows, (*files.values(), runtime))
        runtime,owners=observe_vision(files,runtime,code,scripts,ids,lifecycle,placed=placed)
        return code,runtime,owners
    if "VisRevealerCreate" not in runtime+code and "VisRevealArea" not in runtime+code:
        return code,runtime,{}
    span = core.vision_span(code)
    if span is None:
        return code, runtime, {}
    boundary, split = span
    prefix = code[:boundary]
    scripts_view={"main":code[split:]}
    from .vision_grids import named_grids
    proofs = named_grids(code, scripts) if not files else {}
    # Continuation lowering moves trigger actions into workers and replaces
    # EventUnit() with a captured argument. Prove the complete author program
    # before lowering, then require matching lifecycle calls in the output.
    program = original if original is not None else "\n".join((code, *files.values()))
    placed = {}
    if "VisRevealerLastCreated" in program:
        placed = verified_sources(program, fields(prefix), ids, (scripts_view["main"], runtime),
                                  getattr(scripts, "motion_ids", ()))
    runtime,owners=observe_vision(scripts_view,runtime,"",scripts,ids,lifecycle,declarations=prefix,proofs=proofs,placed=placed)
    if not owners and "UMSR47_SaveVision();" not in lifecycle.capture:
        return code,runtime,{}
    headers = core.vision_prototypes(runtime) if split < boundary else ""
    return code[:split]+headers+scripts_view["main"],runtime,owners
