"""Galaxy Trigger Recovery syntax trees. Only the vendored language tools execute, never map code."""
import json
import re
from functools import lru_cache
from pathlib import Path
from bisect import bisect_left

SDK = Path(__file__).with_name("recovery")


@lru_cache(maxsize=1)
def _sdk_chunks():
    # Resolve the fixed MIT language-core modules without filesystem imports in JS.
    chunks = []
    for name in ("types", "utils", "scanner", "parser", "binder", "checker", "printer"):
        code = (SDK / (name + ".js")).read_text(encoding="utf-8-sig")
        # Upstream bundling expanded dot tokens into module paths, even in
        # numeric literal checks and property access printing.
        code = code.replace('"./index.js"', '"."')
        # No editor process, URI access or Node runtime in the frozen application.
        if name == "checker":
            code = code.replace("import * as lsp from 'vscode-languageserver-types';",
                                "const lsp = {DiagnosticTag:{Unnecessary:1}};")
            code = code.replace("import { URI } from 'vscode-uri';",
                                "const URI = {parse:fsPath=>({fsPath})};")
        names = re.findall(r"^export (?:function|var|class) (\w+)", code, re.M)
        code = re.sub(r'^import (.+?) from "\./(\w+)\.js";',
                      lambda m: "const " + m[1].removeprefix("* as ") + " = sdk_" + m[2] + ";", code, flags=re.M)
        code = re.sub("^export ", "", code, flags=re.M)
        chunks.append("const sdk_" + name + "=(()=>{\n" + code + "\nreturn {" + ",".join(names) + "};})();")
    return tuple(chunks)


@lru_cache(maxsize=2)
def _assemble(worker):
    chunks = list(_sdk_chunks())
    # Simple and full Recovery projects share the same SDK identities.
    # A prefix alone cannot establish that a user call preserves a handle.
    core = json.loads(_signatures())["core"]
    control_calls = {
        name: len(signature) - 1 for name, signature in core.items()
        if signature[1:2] == ["int"] and name.startswith((
            "DialogControlSet", "DialogControlIs", "DialogControlGet",
            "DialogControlFade", "DialogControlCreateInPanel", "libNtve_gf_SetDialogItem"))
    }
    chunks.append("const umsControlArities = new Map(" + json.dumps(list(control_calls.items())) + ");")
    from ..catalog.control_reads import CONTROL_READS
    borrowed = []
    for helper, (native, prop) in CONTROL_READS.items():
        sig = core.get(helper)
        if (sig and sig[1:]==["int","int"] and core.get(native)==[*sig, "int"]
                and core.get(prop)=="int"):
            borrowed.append(helper)
    chunks.append("const umsUIReads = new Set(" + json.dumps(borrowed) + ");")
    constants = [k for k in core if k.startswith("c_") and core[k]=="int"]
    chunks.append("const umsUIConstants = new Set(" + json.dumps(constants) + ");")
    # Native calls whose own execution preserves the current dialog.
    # Argument effects and user declarations are checked separately.
    from ..catalog.dialog_effects import control_argument_arities, control_tail_arities, owner_arities
    from ..catalog.dialog_effects import dimension_arities
    chunks.append("const umsDimensionReads = new Map(" + json.dumps(dimension_arities(core)) + ");")
    arguments = control_argument_arities(core)
    chunks.append("const umsControlTail = new Map(" + json.dumps(control_tail_arities(core)) + ");")
    chunks.append("const umsControlArguments = new Map(" + json.dumps(arguments) + ");")
    chunks.append("const umsOwnerNeutral = new Map(" + json.dumps(owner_arities(core)) + ");")
    cursors = ("PlayerGroupLoopCurrentDeprecated", "PlayerGroupLoopCurrent", "IntLoopCurrent", "IntLoopCurrentDeprecated")
    reads = [name for name in cursors if core.get(name) == ["int"]]
    chunks.append("const umsPlacementCursors = new Set(" + json.dumps(reads) + ");")
    neutral = ("CatalogFieldValueGet", "IntLoopBegin", "IntLoopCurrent",
               "IntLoopCurrentDeprecated", "IntLoopDone", "IntLoopEnd", "IntLoopStep")
    arities = [[name, len(core[name])-1] for name in neutral if name in core]
    chunks.append("const umsDialogNeutral = new Map(" + json.dumps(arities) + ");")
    ui_calls = {
        name: len(signature) - 1 for name, signature in core.items()
        if name=="libNtve_gf_DialogItemIsChecked" or name.startswith(("Dialog", "libNtve_gf_CreateDialogItem", "libNtve_gf_SetDialogItem",
                            "libNtve_gf_GetDialogItem"))
    }
    chunks.append("const umsUIArities = new Map(" + json.dumps(list(ui_calls.items())) + ");")
    # These calls cannot read the last-created control. Some change the
    # world and must never be copied into a reconstruction recipe.
    cursor_independent = (
        "PointWithOffsetPolar", "UnitGetCustomValue", "UnitGetOwner", "UnitGetPosition",
        "UnitGroupCount", "UnitGroupUnitFromEnd", "UnitSetPosition", "Wait", "TriggerEnable",
        "RegionGetCenter", "PlayerGroupNextPlayer", "CameraPan", "PlayerGroupActive",
        "PlayerGroupAll", "DialogLastCreated", "DialogCreate", "DialogSetImageVisible",
        "TextTimeFormat", "StringToText", "ColorWithAlpha", "libNtve_gf_SetDialogItemStyle",
    )
    arities = [[name, len(core[name])-1] for name in cursor_independent if name in core]
    if not worker:
        from ..catalog.dialog_effects import handoff_read_arities
        chunks.append("const umsHandoffReads = new Map(" + json.dumps(handoff_read_arities(core)) + ");")
        from ..catalog.dialog_effects import dispatch_tail_arities, unit_tail_arities, flow_arities
        from ..catalog.cursor_natives import cursor_native_arities, cursor_helpers, swarm_cursor_actions, trigger_subscriptions
        catalog = json.loads((SDK.parents[1] / "catalog/signatures.json").read_text(encoding="utf8"))
        subscriptions = list(trigger_subscriptions(catalog, core))
        chunks.append("const umsTriggerSubscriptions = new Map(" + json.dumps(subscriptions) + ");")
        checked = cursor_native_arities(catalog, core)
        sound_wait = catalog.get("SoundWait", {})
        sound_ok = (sound_wait.get("sdk") == sound_wait.get("editor97563")
                    == core.get("SoundWait") == ["void", "sound", "fixed", "int"])
        chunks.append("const umsCursorSoundWait = " + json.dumps(sound_ok) + ";")
        from ..catalog.cursor_natives import cursor_factories
        chunks.append("const umsCursorFactories = new Map(" + json.dumps(cursor_factories(catalog, core)) + ");")
        chunks.append("const umsSwarmActions = new Map(" + json.dumps(swarm_cursor_actions(catalog, core)) + ");")
        chunks.append("const umsCursorHelpers = new Map(" + json.dumps(cursor_helpers(core)) + ");")
        chunks.append("const umsCursorNatives = new Map(" + json.dumps(checked) + ");")
        chunks.append("const umsFlowCalls = new Map(" + json.dumps(flow_arities(core)) + ");")
        chunks.append("const umsDispatchCursorTail = new Map(" + json.dumps(dispatch_tail_arities(core)) + ");")
        chunks.append("const umsUnitCursorTail = new Map(" + json.dumps(unit_tail_arities(core)) + ");")
        # Gameplay and text-tag calls may change the world but cannot consume
        # the implicit dialog-control cursor. Used only for dispatch analysis.
        gameplay = (
            "IntToText", "PlayerGroupCount", "PlayerGroupSingle",
            "Point", "RandomInt", "RegionRandomPoint",
            "RegionRect", "StringExternal", "TextTagAttachToUnit",
            "TextTagCreate", "TextTagLastCreated", "TextTagSetText",
            "UnitAbilityEnable", "UnitCreate", "UnitGetPropertyFixed",
            "UnitLastCreated", "UnitSelect", "UnitSetCustomValue",
            "UnitStatusBarClearOverride", "libNtve_gf_CreateUnitsWithDefaultFacing", "libNtve_gf_SetDialogItemText",
            "TextTagSetColor", "libNtve_gf_ConvertPlayerColorToColor", "PlayerGetColorIndex",
            "TextTagShow", "CatalogFieldValueGet",
        )
        chunks.append("const umsGameplayCursor = new Map(" + json.dumps(
            [[name, len(core[name])-1] for name in gameplay if name in core]) + ");")
        chunks.append("const umsCursorIndependent = new Map(" + json.dumps(arities) + ");")
    # Keep query order deterministic for the CLI and the frozen application.
    # All modules share a single Recovery VM and read-only syntax tree.
    queries = (
        "flow", "binding", "analysis_file", "startup_symbols",
        "references", "trigger_factories", "region_batches", "objective_members", "object_references", "board_families",
        "state", "dialog_roots", "exclusive_seats", "broadcasts", "seat_windows", "window_recipe", "wait_windows", "alias_transfers", "overlay", "motion", "anonymous_slots", "delayed_parents", "dialog_aliases", "cursor_workers", "sentinel_reads", "list_controls", "control_replacements", "cursor_flow", "loop_publications", "column_updates", "retained_labels", "loop_anchors", "click_routes", "cell_ranges", "startup_positions", "panel_surfaces", "stock_parts", "stock_slots", "startup_windows", "fixed_windows", "caption_exit", "startup_backdrops", "layout_groups", "startup_anchors", "control_effects", "caller_dialog", "panel_shells", "panel_rows", "ui_ownership", "scenario_effects", "marker_arrays", "presentation_effects", "screen_wait", "delayed_labels", "event_borrows", "region_arguments", "shape_families", "world_effects",
        "tree", "worker_analysis", "call_sites", "worker_sites",
        "branch_factories", "passive_layouts", "window_lifetime", "presets", "conditional_windows", "journal_rows", "layer_rows", "startup_edges", "seat_captions", "repeated_windows", "staged_controls", "refresh_loop", "dialogs", "ui_factories", "ui_startup",
    )
    if worker:
        # Standalone queries reuse one read-only parser. Keep project-only
        # passes out of that VM so changing a widget proof cannot invalidate
        # the registration, shape and worker-site caches for every include.
        modules = set("""
            alias_transfers analysis_file startup_symbols board_families broadcasts call_sites conditional_windows delayed_labels
            dialog_aliases dialog_roots dialogs event_borrows journal_rows layer_rows marker_arrays
            motion objective_members object_references overlay passive_layouts presentation_effects presets
            references refresh_loop region_batches repeated_windows scenario_effects
            screen_wait staged_controls state trigger_factories ui_factories ui_startup
            wait_windows window_lifetime window_recipe worker_analysis worker_sites world_effects
        """.split())
        # Listener rules are independent worker queries. Keep changes to
        # these proofs out of the project-wide binding and AST cache keys.
        queries = tuple(q for q in queries if q in modules) + ("union_listeners", "local_listeners", "journal_lists")
    return "\n".join(chunks) + "\n".join(
        (SDK / f"{name}.js").read_text(encoding="utf-8") for name in queries
    )


def _bundle():
    return _assemble(False)


def _worker_vm(full=False):
    from .query_cache import RecoveryQueries
    return RecoveryQueries(_assemble(True), full)


@lru_cache(maxsize=1)
def _validation_bundle():
    # Keep syntax and declaration-order checks independent of map analysis.
    # Cache exactly the code executed, including all vendored SDK modules.
    rules = (SDK / "worker_analysis.js").read_text(encoding="utf-8")
    return "\n".join((*_sdk_chunks(), rules))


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
def _signatures():
    catalog = json.loads((SDK.parents[1] / "catalog/signatures.json").read_text(encoding="utf8"))
    types = json.loads((SDK.parents[1] / "catalog/sdk_types.json").read_text(encoding="utf8"))
    types["core"].update({name: row.get("sdk") or row["editor97563"] for name,row in catalog.items()
                  if row.get("sdk") or row.get("editor97563")})
    return json.dumps(types)


def _parser_input(source):
    # Recovery handles // trivia. Mask only complete block comments outside strings.
    if "/*" not in source:
        return source
    from ..native import core
    if core is not None:
        masked = core.mask_source(source, True)
        if masked is not None:
            return masked
    from ..parser.lexer import TOKEN
    return TOKEN.sub(lambda m: re.sub(r"[^\r\n]", " ", m[0])
                     if m.lastgroup == "comment" and m[0].startswith("/*") else m[0],source)


@lru_cache(maxsize=1)
def _entry_bundle():
    return "\n".join((*_sdk_chunks(), (SDK / "entry_point.js").read_text(encoding="utf-8")))


@lru_cache(maxsize=1)
def _scroll_bundle():
    return "\n".join((*_sdk_chunks(), (SDK / "scroll_targets.js").read_text(encoding="utf-8")))


def scroll_targets(actions):
    from .query_cache import RecoveryQueries
    prefix = "void Test(){\n"
    text = _parser_input(prefix+actions+"\n}")
    raw = RecoveryQueries(_scroll_bundle(), False).get("umsScrollTargets")(text)
    extra = [m.start()+i+1 for i,m in enumerate(re.finditer(r"[\U00010000-\U0010ffff]", text))]
    for row in json.loads(raw):
        offsets = [p - bisect_left(extra, p) - len(prefix) for p in row]
        if all(0 <= p < len(actions) for p in offsets):
            yield offsets


def entry_span(source):
    """Find a single initializer without computing a disposable widget index."""
    from .query_cache import RecoveryQueries
    from ..parser.lexer import tokens
    text = _parser_input(source)
    raw = RecoveryQueries(_entry_bundle(), False).get("umsEntryPoint")(text)
    if not raw:
        return None
    offsets = json.loads(raw)
    extra = [m.start()+i+1 for i,m in enumerate(re.finditer(r"[\U00010000-\U0010ffff]", text))]
    start, opening, limit = (p - bisect_left(extra, p) for p in offsets)
    if not (0 <= start < opening < limit <= len(source)) or source[opening] != "{":
        return None
    # Recovery includes trailing trivia in .end. A comment containing a
    # closing brace must never become the insertion point.
    depth = 0
    for t in tokens(source[opening:limit]):
        if t.text == "{":
            depth += 1
        elif t.text == "}":
            depth -= 1
            if depth == 0:
                return start, opening+1, opening+t.start
    return None


def analyze_project(files):
    """Bind the entire resolved include set in one isolated Recovery project."""
    if not files:
        return {}
    files = {path:_parser_input(source) for path,source in files.items()}
    vm = _vm(full=True)
    results = json.loads(vm.get("umsProject")(json.dumps(list(files.items())), _signatures()))
    return {path: _ranges(source, tree) for (path,source), tree in zip(files.items(), results, strict=True)}


def parse_tree(source, full=False):
    if full:
        return analyze_project({"input.galaxy":source})["input.galaxy"]
    source = _parser_input(source)
    return _ranges(source, json.loads(_vm().get("umsTree")(source, False)))


def _surrogate_offsets(source):
    # JS ranges count UTF-16 code units, Python slices count Unicode code points.
    # Keep the common BMP-only path in the regex engine. Python slices still
    # require one correction per UTF-16 surrogate pair, including adjacent ones.
    return [match.start()+i+1 for i,match in
             enumerate(re.finditer(r"[\U00010000-\U0010ffff]",source))]


def _widget_ranges(widgets, extra):
    for group, column in (("delayedChildren", 2), ("claimSlots", 2), ("assignmentAxes", 2), ("dialogPublications", 1), ("buttonTransfers", 2), ("recipes", 4), ("unboundChildren", 2), ("anonymousPlans", 2)):
        for site in widgets.get(group, ()):
            site[column] -= bisect_left(extra, site[column])
    for site in widgets.get("delayedParents", ()):
        for column in (1, 2, 3):
            site[column] -= bisect_left(extra, site[column])
    for plan in widgets.get("anonymousPlans", ()):
        for site in plan[4]:
            for column in (2, 3, 4):
                site[column] -= bisect_left(extra, site[column])
    for group,column in (("widgetOwners",2),("helperControls",3),("dialogAliases",1),("localRetirements",1),("cursorCandidates",1)):
        for site in widgets.get(group, ()):
            owner=site[column]
            if owner and owner.startswith("#") and owner[1:].isdigit():
                offset=int(owner[1:])
                site[column]="#"+str(offset-bisect_left(extra,offset))
    for site in widgets.get("placements", ()):
        site[1] -= bisect_left(extra,site[1])
    for site in widgets.get("helperControls", ()):
        for column in (4,5):
            site[column] -= bisect_left(extra,site[column])
    for site in widgets.get("widgetRetirements", ()):
        site[2] -= bisect_left(extra,site[2])
    for site in widgets.get("literalSlots", ()):
        site[2] -= bisect_left(extra,site[2])
    for site in widgets.get("pendingControlSlots", ()):
        site[2] -= bisect_left(extra,site[2])
    for site in widgets.get("unprovenGetters", ()):
        site[2] -= bisect_left(extra,site[2])
    for site in widgets["constructors"]:
        site[0] -= bisect_left(extra,site[0])
    for site in widgets["directWidgets"]:
        site[2] -= bisect_left(extra,site[2])
    for site in widgets.get("startupCaptions", ()):
        for column in ("decl", "stop"):
            site[column] -= bisect_left(extra, site[column])
    for group in widgets.get("layoutGroups", ()):
        for column in ("decl", "stop"):
            group[column] -= bisect_left(extra, group[column])
        for part in group["parts"]:
            for i in (2, 3, 4):
                part[i] -= bisect_left(extra, part[i])
    for family in widgets.get("atomicWindows", ()):
        if len(family)==4:
            family[3] = [p-bisect_left(extra,p) for p in family[3]]
    for site in widgets.get("broadcasts", ()):
        for column in ("decl","capture","start","stop"):
            site[column] -= bisect_left(extra,site[column])
    for site in widgets.get("startupAnchors", ()):
        site[2] -= bisect_left(extra, site[2])
        site[3] = [pos - bisect_left(extra, pos) for pos in site[3]]
        if len(site) == 5:
            site[4][0] -= bisect_left(extra, site[4][0])
    for site in widgets.get("loopPublications", ()):
        site[2] -= bisect_left(extra, site[2])
        site[3] = [pos - bisect_left(extra, pos) for pos in site[3]]
        for reset in site[4]:
            reset[0] -= bisect_left(extra, reset[0])
    for site in widgets.get("literalCells", ()):
        site[2] -= bisect_left(extra, site[2])
        site[3] = [[pos - bisect_left(extra, pos) for pos in pair] for pair in site[3]]
        for reset in site[4]:
            reset[0] -= bisect_left(extra, reset[0])
    for site in widgets.get("overwrittenClaims", ()):
        for column in (1, 2):
            site[column] -= bisect_left(extra, site[column])
    for site in widgets["registrations"]:
        site[2] -= bisect_left(extra,site[2])
    for site in widgets.get("factorySites", []):
        site[1] -= bisect_left(extra,site[1])
    offsets = widgets["late"]
    offsets[:] = [pos - bisect_left(extra, pos) for pos in offsets]


def _ranges(source, tree):
    extra = _surrogate_offsets(source)
    if extra:
        if tree.get("widgets"):
            _widget_ranges(tree["widgets"], extra)
        for record in tree["preambles"]:
            for i in range(4):
                record[i] -= bisect_left(extra, record[i])
        for nodes in (tree['functions'], tree['calls'], tree['nodes']):
            for node in nodes:
                for i in (0, 1):
                    node[i] -= bisect_left(extra, node[i])
    return tree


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
    widgets = json.loads(raw)
    extra = _surrogate_offsets(text)
    if extra:
        _widget_ranges(widgets, extra)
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
    import quickjs
    if len(text) < 4 * 1024 * 1024:
        vm, worker = _worker_parser()
        try:
            return vm.get(name)(text, *args)
        except quickjs.JSException as exc:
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
    # Keep large generated source checks independent of constructor rules.
    rules = [(SDK / file).read_text(encoding="utf-8")
             for file in ("analysis_file.js", "call_sites.js")]
    return "\n".join((*_sdk_chunks(), *rules))


def _large_call_sites(text, names, exclude_local):
    """Reuse complete declaration chunks across target sets and small rewrites."""
    from .query_cache import RecoveryQueries
    vm = RecoveryQueries(_call_bundle(), True)
    vm.set_memory_limit(768 * 1024 * 1024)
    query = vm.get("umsCallSites")
    wanted = set(names)
    parts = []
    offset = 0
    for _, chunk in _binding_chunks(text):
        result = json.loads(query(chunk, None))
        if result is None:
            return None
        local, sites = result
        # A definition in the last piece shadows calls even in the first.
        if exclude_local:
            wanted.difference_update(local)
        parts.append([(a+offset, b+offset, name) for a,b,name in sites if name in wanted])
        offset += len(chunk.encode("utf-16-le")) // 2
    # The Recovery traversal visits top-level declarations in reverse order.
    return [[a,b,name] for part in reversed(parts) for a,b,name in part if name in wanted]


def call_sites(source, names, *, exclude_local=False):
    """Direct identifier calls only. None means syntax diagnostics."""
    text = _parser_input(source)
    if len(text) > 2_621_440:
        sites = _large_call_sites(text, names, exclude_local)
    else:
        sites = json.loads(_query("umsCallSites", text, json.dumps(sorted(names)), exclude_local))
    if not sites:
        return sites
    return _ranges(text, dict(functions=[], calls=sites, nodes=[], preambles=[]))["calls"]


def area_reveals(source, placed):
    if "VisRevealArea" not in source:
        return []
    text = _parser_input(source)
    sites = json.loads(_query("umsRevealDurations", text, json.dumps(list(placed))))
    if not sites:
        return sites
    return _ranges(text, dict(functions=[], calls=sites, nodes=[], preambles=[]))["calls"]


def anonymous_vision(source, placed):
    """Return all standalone revealer constructors or None for opaque geometry."""
    if "VisRevealerCreate" not in source:
        return []
    text = _parser_input(source)
    sites = json.loads(_query("umsAnonymousVision", text, json.dumps(list(placed))))
    if not sites:
        return sites
    return _ranges(text, dict(functions=[], calls=sites, nodes=[], preambles=[]))["calls"]


def action_statements(source):
    """Return direct block statement spans for a script or GUI action body."""
    for prefix, suffix in (("void UMSFragment(){\n", "\n}"), ("", "")):
        text = _parser_input(prefix + source + suffix)
        rows = json.loads(_query("umsActionStatements", text))
        if rows is None:
            continue
        _ranges(text, dict(functions=[], calls=rows, nodes=[], preambles=[]))
        return [(start-len(prefix), end-len(prefix), name) for start, end, name in rows]
    raise ValueError("Invalid visual action syntax")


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


def region_batches(source):
    """Return conditional region factories in their original execution order."""
    return json.loads(_query("umsRegionBatches", _parser_input(source)))


def moved_regions(source):
    text = _parser_input(source)
    return json.loads(_query("umsMovedRegions", text))


def panel_stamps(source):
    """Return generated generation-stamp writers and readers by dialog expression."""
    if '"UMS47.Sequence."' not in source:
        return (), ()
    vm, _ = _worker_parser()
    result = json.loads(vm.get("umsPanelStamps")(_parser_input(source)))
    if result is None:
        raise ValueError("Invalid panel worker syntax")
    return result


def verify_worker(source):
    """Reject an invalid continuation before replacing the author's callback."""
    errors = json.loads(_worker_validator()(_parser_input(source)))
    if errors:
        raise ValueError(f"Recovery rejected generated worker: {errors[0]}")


def image_plan(declarations, actions):
    """Select a re-creatable image using AST identity, never a stored engine ID."""
    if "libNtve_gf_CreateDialogItemImage" not in actions or "DialogControlDestroy(" not in actions:
        return None
    vm, _ = _worker_parser()
    source = "bool Probe(){\n" + "\n".join(declarations) + "\n" + actions + "\n}"
    result = vm.get("umsImagePlan")(_parser_input(source))
    return json.loads(result) if result else None


def dialog_group(declarations, actions):
    """Prove that a private popup can be rebuilt independently of game actions."""
    if "DialogCreate(" not in actions or "DialogSetTransparency(" not in actions:
        return None
    vm, _ = _worker_parser()
    source = "bool Probe(){\n" + declarations + "\n" + actions + "\n}"
    result = vm.get("umsDialogGroup")(_parser_input(source))
    return json.loads(result) if result else None


def parent_recipe(source, parent, *, with_claim=False):
    if "UMSL47_DialogLastCreated(" not in source:
        return None
    vm, _ = _worker_parser()
    from ..presentation import binding_key
    key = binding_key(parent, "Dialog")
    recipe = vm.get("umsImageParent")(_parser_input(source),parent,key)
    if not recipe:
        return None
    body, claimed = json.loads(recipe)
    return (body,key if claimed else None) if with_claim else body


def _binding_chunks(source, limit=400_000):
    """Split at complete top-level statements. Keep struct closing semicolons."""
    from ..native import core
    if core is not None and len(source) > limit > 0:
        ranges = core.binding_chunks(source, limit)
        if ranges is not None:
            for line, start, end in ranges:
                yield line, source[start:end]
            return
    from ..parser.lexer import TOKEN
    start = depth = line = 0
    prev = ""
    if len(source)>limit:
        for m in TOKEN.finditer(source):
            if m.lastgroup in ("comment", "space"):
                continue
            token = m[0]
            if token=="{":
                if depth==0:
                    function = prev==")"
                depth+=1
            elif token=="}":
                depth-=1
            if depth==0 and (token==";" or (token=="}" and function)) and m.end()-start>=limit:
                piece=source[start:m.end()]
                yield line,piece
                line+=piece.count("\n")
                start=m.end()
            prev=token
    if start<len(source):
        yield line,source[start:]


def check_binding_order(files):
    """Merge AST summaries across chunks so cross-function forward uses cannot disappear."""
    report=[]
    bodies={}
    for path,source in files.items():
        if not re.search(r"\bums\w*",source,re.I):
            continue
        decl,first,calls={},{},{}
        for part,(line,chunk) in enumerate(_binding_chunks(source)):
            if not re.search(r"\bums\w*",chunk,re.I):
                continue
            vm=_validation_vm(full=True)
            encoded=vm.get("umsBindingOrder")(_parser_input(chunk))
            if not encoded:
                report.append(f"RecoveryPartial\t{path}\tCannot validate generated binding order from line {line+1}")
                break
            declarations,refs,invocations,definitions=json.loads(encoded)
            for name,row in definitions:
                location=f"{path}:{line+row}"
                if name in bodies:
                    raise ValueError(f"{location}: duplicate function {name}, first defined at {bodies[name]}")
                bodies[name]=location
            for name,pos,row,fn in declarations:
                decl.setdefault(name,((part,pos),line+row,fn))
            for dest,items in ((first,refs),(calls,invocations)):
                for name,pos,row in items:
                    dest.setdefault(name,((part,pos),line+row))
        else:
            report.append(f"DeclarationOrder\t{path}\tGenerated bindings checked")
        for symbol,(where,row,fn) in decl.items():
            use=(calls if fn else first).get(symbol)
            if use and use[0]<where:
                raise ValueError(f"{path}:{use[1]}: {symbol} used before declaration on line {row}")
    return "".join(line+"\n" for line in report)

@lru_cache(maxsize=3)
def trigger_sites(source):
    """Return Recovery callee offsets in Python code points, including GUI snippets."""
    if "TriggerCreate" not in source and "TriggerDestroy" not in source:
        return (), ()
    vm, _ = _worker_parser()
    masked = _parser_input(source)
    raw = vm.get("umsTriggerSites")(masked)
    if raw is None:
        raise ValueError("Recovery could not parse trigger registrations")
    rows, definitions = json.loads(raw)
    extra = []
    for i, char in enumerate(masked):
        if ord(char) > 65535:
            extra.append(i + len(extra) + 1)
    result = []
    for offset, name, literal in rows:
        at = offset - bisect_left(extra, offset)
        if at < 0 or not source.startswith(name, at):
            raise ValueError(f"Recovery trigger span mismatch at {at}")
        result.append((at, name, literal))
    return tuple(result), tuple(definitions)

def trigger_factories(source,clock_keys=()):
    """Literal callback ownership across the map and its resolved local files."""
    if "TriggerDestroy" not in source:
        return {}
    vm, _ = _worker_parser()
    return json.loads(vm.get("umsTriggerFactories")(_parser_input(source),json.dumps(sorted(clock_keys))))

@lru_cache(maxsize=1)
def table_schema(source):
    """Derive only literal keys and numeric families with consistent global writes."""
    if "DataTableSet" not in source:
        return [], []
    vm, _ = _worker_parser()
    fixed,families=json.loads(vm.get("umsTableDeclarations")(_parser_input(source)))
    return sorted(fixed),sorted(families)


def table_declarations(source):
    return table_schema(source)[0]


@lru_cache(maxsize=1)
def _constant_events():
    """Only direct native subscriptions with matching engine and SDK signatures."""
    catalog = json.loads((Path(__file__).parents[1] / "catalog/signatures.json").read_text("utf-8"))
    sdk = json.loads((SDK.parents[1] / "catalog/sdk_types.json").read_text("utf-8"))["core"]
    events = {
        name: row["sdk"][2:] for name, row in catalog.items()
        if name.startswith("TriggerAddEvent") and name not in ("TriggerAddEventTimeElapsed", "TriggerAddEventTimePeriodic")
        and row.get("sdk", [])[:2] == ["void", "trigger"] and row["sdk"] == row.get("editor97563")
    }
    constants = {name: kind for name, kind in sdk.items()
                 if name.startswith("c_") and isinstance(kind, str)
                 and kind in ("int", "fixed", "bool", "string")}
    constructors = {name: row["sdk"] for name,row in catalog.items()
                    if name in ("EventKeyPressed","EventUnit","UnitRefFromUnit","GameIsTestMap","TriggerDestroy","RegionGetBoundsMin","RegionGetBoundsMax","PointGetX","PointGetY","PlayerGroupPlayer","PlayerGroupActive","UnitFromId","UnitGetPosition","PointWithOffset","RegionRect","RegionCircle","Point","EventUnitRegion","RegionGetCenter","RegionFromId","RegionFromName","PointFromId","AbilityCommand","UnitRefFromVariable","UnitRefToUnit")
                    and row.get("sdk") and row["sdk"] == row.get("editor97563")}
    # Native borrowed handles can occur outside argument zero. Only allow
    # audited operations and only when both signatures agree.
    borrowed = {}
    for name, signature in {"TriggerSkippableBegin": ["void", "playergroup", "int", "trigger", "bool", "bool"]}.items():
        row = catalog.get(name, {})
        if row.get("sdk") == row.get("editor97563") == signature:
            borrowed[name] = [len(signature)-1, signature.index("trigger")-1]
    return json.dumps({"events": events, "constants": constants, "constructors": constructors,
                       "borrowed": borrowed})



def startup_unit_inputs(source, region_ids):
    """Require one registration on a known placed region during map startup."""
    if not region_ids or "TriggerAddEventUnitRegion" not in source or "UnitRefFromUnit" not in source:
        return {}
    vm, _ = _worker_parser()
    return json.loads(vm.get("umsTriggerFactories")(
        _parser_input(source), "[]", _constant_events(),
        json.dumps({"unitInputs":[1], "RegionFromId":sorted(region_ids)})))


def startup_key_inputs(source):
    """Return sole startup registrations needing an observed event key."""
    if "TriggerAddEventKeyPressed" not in source or "EventKeyPressed" not in source:
        return {}
    vm, _ = _worker_parser()
    return json.loads(vm.get("umsTriggerFactories")(
        _parser_input(source), "[]", _constant_events(), '{"keyInputs":[1]}'))


def permanent_triggers(source, clock_keys=(), region_ids=(), point_ids=(), region_names=(), variable_units=False, timer_fields=(), placed_listeners=(), startup_timers=None, unit_ids=(), range_points=None, player_events=None, region_events=None, library_startup=False, session_modes=None, dynamic_circles=False, replacement_owners=False, timer_filters=None, unused_actions=(), screen_callbacks=()):
    if "TriggerCreate" not in source and not (startup_timers is not None and timer_fields and "TimerCreate" in source):
        return {}
    vm, _ = _worker_parser()
    # Instrumentation may add references after the initial include audit.
    # Require both trees to agree before ignoring any callback handoff.
    if unused_actions and "libNtve_gf_DisplayScreenButton" in source:
        tree = index(source)
        unused_actions = (() if tree["errors"] else
                          set(unused_actions).intersection(tree["widgets"]["unusedActions"]))
    else:
        unused_actions = ()
    result = json.loads(vm.get("umsTriggerFactories")(
        _parser_input(source), json.dumps(sorted(clock_keys)), _constant_events(),
        json.dumps({**({"libraryStartup":[1]} if library_startup else {}),
                    **({"modeGates":[1]} if session_modes is not None else {}),
                    **({"dynamicCircles":[1]} if dynamic_circles else {}),
                    **({"replacementOwners":[1]} if replacement_owners else {}),
                    "unusedActions":sorted(unused_actions), "screenCallbacks":sorted(screen_callbacks),
                    "RegionFromId":region_ids, "PointFromId":point_ids, "RegionFromName":region_names,
                    "observeBounds":[1] if region_events is not None else [], "observePlayers":[1] if player_events is not None else [],
                    **({"timerFilters":[1]} if timer_filters is not None and startup_timers is not None else {}),
                    "timerFields":sorted(timer_fields), "rangeUnits": sorted(unit_ids) if range_points is not None else []}),
        variable_units, json.dumps(placed_listeners), startup_timers is not None or range_points is not None or player_events is not None or region_events is not None
    ))
    if session_modes is not None and isinstance(result, list):
        result, observed = result
        session_modes.update(observed)
    elif isinstance(result, list):
        result, keys, ranges, selectors, bounds, filters = result
        if timer_filters is not None:
            timer_filters.update({k:v for k,v in filters.items() if k in result and v})
        if region_events is not None:
            region_events.update({k:v for k,v in bounds.items() if k in result})
        if player_events is not None:
            player_events.update({k:v for k,v in selectors.items() if k in result})
        if startup_timers is not None:
            startup_timers.update(keys)
        if range_points is not None:
            range_points.update({k:v for k,v in ranges.items() if k in result})
    return result


def objective_members(source, external=()):
    if "ObjectiveCreate" not in source or "ObjectiveLastCreated" not in source:
        return []
    return json.loads(_query("umsObjectiveMembers", _parser_input(source), json.dumps(sorted(external))))


def owned_objectives(source):
    if "ObjectiveCreate" not in source:
        return set()
    vm, _ = _worker_parser()
    return set(json.loads(vm.get("umsOwnedObjectives")(_parser_input(source))))


def board_families(source, excluded):
    if "BoardCreate" not in source or "BoardDestroy" not in source or "BoardLastCreated" not in source:
        return set()
    core = json.loads(_signatures())["core"]
    # Only allowed in the original sequence. In particular BankSave may
    # occur while building a table but must never execute during replay.
    allowed = {
        "BankSave","BankValueGetAsInt","BankValueSetFromInt","Color","ColorWithAlpha",
        "FixedToText","IntToFixed","IntToText","PlayerGetColorIndex","PlayerName",
        "PlayerGroupAll","PlayerStatus","PlayerType","StringExternal","StringToText",
        "TextWithColor","libNtve_gf_ConvertPlayerColorToColor",
    } | {name for name in core if name.startswith("Board")}
    if allowed.intersection(excluded):
        return set()
    arities = [[name,len(core[name])-1] for name in sorted(allowed) if name in core]
    result = json.loads(_query("umsBoardFamilies", _parser_input(source), json.dumps(arities)))
    if any(field.split("[")[0] in excluded for field in result):
        return set()
    return set(result)


def private_boards(source):
    if "BoardCreate" not in source:
        return set()
    vm, _ = _worker_parser()
    return set(json.loads(vm.get("umsPrivateBoards")(_parser_input(source))))


def private_countdowns(source, *, retire=False):
    if "TimerWindowCreate" not in source:
        return {}
    vm, _ = _worker_parser()
    return dict(json.loads(vm.get("umsPrivateCountdown")(_parser_input(source), retire)))


def control_origins(source, controls, external=(), *, dialog=False, page_uses=None):
    if not controls:
        return {}
    vm, _ = _worker_parser()
    dimensions = [(name,len(dims)) for name, (_,dims) in controls.items()]
    links = json.loads(vm.get("umsControlOrigins")(
        _parser_input(source), json.dumps(dimensions), json.dumps(sorted(external)), dialog, page_uses is not None
    ))
    if page_uses is not None:
        page_uses.update({field: uses for field, _, uses in links if uses is not None})
    return {entry[0]: entry[1] for entry in links}

def clock_age_arrays(library, source, observed):
    """Only native elapsed reads of a single-start clock can anchor a relative age."""
    names = [name for name, calls in observed.items()
             if sum(fn == "TimerStart" for fn, _ in calls) == 1
             and all(fn in ("TimerStart", "TimerGetElapsed") for fn, _ in calls)]
    if not names:
        return []
    vm, _ = _worker_parser()
    return json.loads(vm.get("umsClockAges")(
        _parser_input(library), _parser_input(source), json.dumps(sorted(names))))


def imported_clocks(library, source, requested):
    """Return library clocks and native call sites outside map instrumentation."""
    if not requested:
        return {}
    vm, _ = _worker_parser()
    return json.loads(vm.get("umsImportedClocks")(
        _parser_input(library), _parser_input(source), json.dumps(sorted(requested))))
