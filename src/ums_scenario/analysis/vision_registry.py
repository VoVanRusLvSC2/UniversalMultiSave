"""Map-scoped revealer identities from Recovery call sites. Preserve sparse aliases."""

from ..frontend.recovery_ast import call_sites, _analysis
from ..native import core
from ..source import fields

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
    plan = _analysis().bind_vision(registry, dict(
        source=source, runtime=runtime, other=code, declarations=declarations,
        mixed=getattr(scripts, "mixed_regions", {}), named=proofs or {}, placed=placed or {},
    ))
    if plan is None:
        return runtime, {}
    original, workers, *bindings = plan
    files[path] = original
    return workers, _publish(scripts, lifecycle, *bindings)


def _publish(scripts, lifecycle, entries, recipes, owners, capture, restore):
    scripts.vision_grids = tuple((path, tuple(axes), sites) for path, axes, sites in entries)
    scripts.vision_recipes = recipes
    lifecycle.capture.extend(capture)
    lifecycle.restore.extend(restore)
    detail = "Tracked revealer owner, region and enabled flag. Explored fog remains engine-owned."
    return dict.fromkeys(owners, detail)


def observe_map(files, runtime, code, scripts, ids, lifecycle, *, original=None):
    """Apply one complete Rust plan to the main script or the selected include."""
    paths = tuple(files)
    patch = _analysis().map_vision(dict(
        code=code, runtime=runtime, original=original,
        includes=[files[p] for p in paths], rows=scripts.rows, ids=list(ids),
        external=getattr(scripts, "external_vision", {}),
        mixed=getattr(scripts, "mixed_regions", {}),
        labels=list(getattr(scripts, "region_names", ())),
        motion=list(getattr(scripts, "motion_ids", ())),
    ))
    if patch is None:
        return code, runtime, {}
    owner, plan = patch
    source, workers, *bindings = plan
    if owner is None:
        code = source
    else:
        files[paths[owner]] = source
    return code, workers, _publish(scripts, lifecycle, *bindings)
