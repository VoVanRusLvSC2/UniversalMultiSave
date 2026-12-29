"""Galaxy Trigger Recovery syntax trees. Only the vendored language tools execute, never map code."""
import json
from functools import lru_cache
from pathlib import Path
from ..native import core as backend

SourcePositions = backend.SourcePositions

SDK = Path(__file__).with_name("recovery")


@lru_cache(maxsize=1)
def _frontend():
    sdk = (SDK.parents[1] / "catalog/sdk_types.json").read_text(encoding="utf-8")
    return backend.RecoveryFrontend(SDK, sdk, _catalog())


def _standalone(role):
    return _frontend().bundle(role)


@lru_cache(maxsize=2)
def _assemble(worker):
    return _frontend().bundle("worker" if worker else "project")


def _bundle():
    return _assemble(False)


def _worker_vm(full=False):
    from .query_cache import RecoveryQueries
    return RecoveryQueries(_assemble(True), full)


@lru_cache(maxsize=1)
def _validation_bundle():
    return _standalone("worker_analysis")


def _validation_vm(full=False):
    from .query_cache import RecoveryQueries
    return RecoveryQueries(_validation_bundle(), full)


@lru_cache(maxsize=1)
def _worker_validator():
    return _validation_vm().get("umsWorkerErrors")


def _vm(full=False):
    from .query_cache import RecoveryQueries
    return RecoveryQueries(_bundle(), full)


@lru_cache(maxsize=1)
def _catalog():
    return (SDK.parents[1] / "catalog/signatures.json").read_text(encoding="utf-8")


@lru_cache(maxsize=1)
def _signatures():
    return _frontend().signatures()


def _parser_input(source):
    # Recovery handles // trivia. Mask only complete block comments outside strings.
    if "/*" not in source:
        return source
    return backend.mask_source(source, True)


def _analysis():
    vm, _ = _worker_parser()
    return backend.RecoveryAnalysis(_frontend(), vm._session, *vm._policy())


def scroll_targets(actions):
    yield from _analysis().scroll_targets(actions)


def entry_span(source):
    return _analysis().entry(source)


def analyze_project(files):
    """Bind the entire resolved include set in one isolated Recovery project."""
    if not files:
        return {}
    results = json.loads(_vm(full=True).project(list(files.items()), _signatures()))
    return dict(zip(files, results, strict=True))


@lru_cache(maxsize=1)
def _tree_vm():
    # Keep one private session for independent, read-only syntax queries.
    # Semantic projects and developer probes must always get their own VM.
    return _vm()


def tree_analysis():
    vm = _tree_vm()
    return backend.RecoveryAnalysis(_frontend(), vm._session, *vm._policy())


def parse_tree(source, full=False):
    if full:
        return analyze_project({"input.galaxy":source})["input.galaxy"]
    return json.loads(_tree_vm().tree(source))


def _ranges(source, tree):
    positions = SourcePositions(source)
    if positions.identity:
        return tree
    return json.loads(positions.convert(json.dumps(tree, ensure_ascii=False), False))


def relink_widgets(text, original, contracts):
    """Reuse map-wide facts and replace only the library-dependent projection."""
    if original["errors"]:
        return None
    vm = _vm()
    linked = json.dumps(contracts)
    raw = vm.get("umsRelinkWidgets")(text, json.dumps(original["lazy"]), linked)
    if not raw:
        return None
    # The base tree already uses Python offsets. Convert only fresh JS facts.
    positions = SourcePositions(text)
    widgets = json.loads(raw if positions.identity else positions.convert(raw, True))
    # Stock writers are AST nodes from the first pass. Their two outputs
    # depend only on the map, and already carry corrected Python offsets.
    for key in ("stockSlots", "stockParts"):
        widgets[key] = original["widgets"][key]
    return dict(original, widgets=widgets)


def index(source):
    from .tree_cache import current
    return _index(current(), source)


@lru_cache(maxsize=3)
def _index(scope, source):
    from .tree_cache import cached
    return cached(scope, source, parse_tree)


@lru_cache(maxsize=1)
def _worker_parser():
    vm = _worker_vm()
    return vm, vm.get("umsWorkerErrors")


def _query(name, text, *args):
    """Retry a resource failure once in isolation, preserving syntax results."""
    if len(text) < 4 * 1024 * 1024:
        vm, worker = _worker_parser()
        try:
            return vm.get(name)(text, *args)
        except backend.RecoveryError as exc:
            # QuickJS can return a bare null exception under memory pressure.
            # A normal JS null result (syntax diagnostics) must not be retried.
            message = str(exc).strip().lower()
            if message != "null" and "out of memory" not in message and "interrupted" not in message:
                raise
            _worker_parser.cache_clear()
            del vm, worker
    fresh = _worker_vm(full=True)
    fresh.set_memory_limit(768 * 1024 * 1024)
    return fresh.get(name)(text, *args)


@lru_cache(maxsize=1)
def _call_bundle():
    return _standalone("call_sites")


def _large_call_sites(text, names, exclude_local):
    """Reuse complete declaration chunks across target sets and small rewrites."""
    from .query_cache import RecoveryQueries
    vm = RecoveryQueries(_call_bundle(), True)
    vm.set_memory_limit(768 * 1024 * 1024)
    query = vm.get("umsCallSites")
    return backend.recovery_calls(text, list(names), exclude_local, lambda part: query(part, None))


def call_sites(source, names, *, exclude_local=False):
    """Direct identifier calls only. None means syntax diagnostics."""
    return json.loads(_analysis().calls(source, list(names), exclude_local))


def area_reveals(source, placed):
    return json.loads(_analysis().vision(source, json.dumps(list(placed)), False))


def anonymous_vision(source, placed):
    return json.loads(_analysis().vision(source, json.dumps(list(placed)), True))


def action_statements(source):
    try:
        return _analysis().statements(source)
    except backend.RecoveryError as error:
        if str(error).startswith("Invalid visual action syntax"):
            raise ValueError(str(error)) from error
        raise


def dialog_retirements(source):
    """Classify destruction once per source. Syntax failures cannot prove lifetime."""
    if "DialogDestroy" not in source and "DialogControlDestroy" not in source:
        return dict(script=False, global_ui=False, all_controls=False)
    text = _parser_input(source)
    result = _query("umsDialogRetirements", text)
    if result is None:
        return dict(script=True, global_ui=True, all_controls=True)
    row = json.loads(result)
    return dict(script=row["script"], global_ui=row["global"], all_controls=row["allControls"])


def _objects(source, kind, names=None, retire=False):
    return json.loads(_analysis().objects(source, kind, names, retire))


def region_batches(source):
    return _objects(source, "regions")


def moved_regions(source):
    return _objects(source, "moved")


def panel_stamps(source):
    return _objects(source, "panels") or ((), ())


def verify_worker(source):
    """Reject an invalid continuation before replacing the author's callback."""
    errors = json.loads(_worker_validator()(_parser_input(source)))
    if errors:
        raise ValueError(f"Recovery rejected generated worker: {errors[0]}")


def image_plan(declarations, actions):
    return json.loads(_analysis().popup("\n".join(declarations), actions, True))


def dialog_group(declarations, actions):
    return json.loads(_analysis().popup(declarations, actions, False))


def parent_recipe(source, parent, *, with_claim=False):
    recipe = json.loads(_analysis().parent(source, parent))
    if recipe is not None:
        return tuple(recipe) if with_claim else recipe[0]


def check_binding_order(files):
    """Keep the per-chunk VM budget independent from the project-wide index."""
    def query(chunk):
        return _validation_vm(full=True).get("umsBindingOrder")(chunk)

    return backend.binding_order(files, query)


def trigger_sites(source):
    """Return Recovery callee offsets in Unicode scalars, including GUI snippets."""
    try:
        rows, definitions = _analysis().trigger_sites(source)
    except backend.RecoveryError as error:
        if str(error).startswith(("Recovery could not parse trigger", "Recovery trigger span mismatch")):
            raise ValueError(str(error)) from error
        raise
    return tuple(rows), tuple(definitions)


def trigger_factories(source, clock_keys=()):
    return json.loads(_analysis().factories(source, list(clock_keys)))


@lru_cache(maxsize=1)
def table_schema(source):
    return tuple(_objects(source, "table"))


def table_declarations(source):
    return table_schema(source)[0]


@lru_cache(maxsize=1)
def _constant_events():
    return _frontend().events()


def startup_unit_inputs(source, region_ids):
    return json.loads(_analysis().startup_input(source, list(region_ids)))


def startup_key_inputs(source):
    return json.loads(_analysis().startup_input(source))


def permanent_triggers(source, clock_keys=(), region_ids=(), point_ids=(), region_names=(),
                       variable_units=False, timer_fields=(), placed_listeners=(), startup_timers=None,
                       unit_ids=(), range_points=None, player_events=None, region_events=None,
                       library_startup=False, session_modes=None, dynamic_circles=False,
                       replacement_owners=False, timer_filters=None, unused_actions=(), screen_callbacks=()):
    """Expose the caller's requested tables. Rust validates and filters them as one unit."""
    linked = ()
    if unused_actions and "libNtve_gf_DisplayScreenButton" in source:
        tree = index(source)
        if not tree["errors"]:
            linked = tree["widgets"]["unusedActions"]
    outputs = {"timers": startup_timers, "ranges": range_points, "players": player_events,
               "bounds": region_events, "filters": timer_filters}
    result = json.loads(_analysis().startup(
        source, list(clock_keys), list(timer_fields),
        (list(region_ids), list(point_ids), list(region_names), list(unit_ids), json.dumps(placed_listeners)),
        (list(unused_actions), list(linked), list(screen_callbacks)),
        tuple(value is not None for value in outputs.values()),
        (variable_units, library_startup, session_modes is not None, dynamic_circles, replacement_owners),
    ))
    outputs["modes"] = session_modes
    for name, target in outputs.items():
        if target is not None and name in result:
            target.update(result[name])
    return result["triggers"]


def objective_members(source, external=()):
    return _objects(source, "members", list(external))


def owned_objectives(source):
    return set(_objects(source, "objectives"))


def board_families(source, excluded):
    return set(_objects(source, "boards", list(excluded)))


def private_boards(source):
    return set(_objects(source, "private_boards"))


def private_countdowns(source, *, retire=False):
    return dict(_objects(source, "countdown", retire=retire))


def control_origins(source, controls, external=(), *, dialog=False, page_uses=None):
    dimensions = [(name, len(dims)) for name, (_, dims) in controls.items()]
    return control_origin_dimensions(source, dimensions, external, dialog, page_uses)


def control_origin_dimensions(source, dimensions, external, dialog=False, page_uses=None):
    links, pages = json.loads(_analysis().origins(
        source, dimensions, list(external), dialog, page_uses is not None))
    if page_uses is not None:
        page_uses.update(pages)
    return links


def clock_age_arrays(library, source, observed):
    uses = [(name, [op for op, _ in calls]) for name, calls in observed.items()]
    return json.loads(_analysis().clock_ages(library, source, uses))


def imported_clocks(library, source, requested):
    return json.loads(_analysis().imported_clocks(library, source, list(requested)))
