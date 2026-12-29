"""Recognize compatible timer window constructors across map restarts."""

from ..native import core


def window_templates(code):
    """Match complete AST siblings, including indexed and pre-styled windows."""
    if "TimerWindowCreate" not in code:
        return {}
    from ..frontend.recovery_ast import _query, _parser_input

    origins = _query("umsWindowOrigins", _parser_input(code), core.window_styles())
    return core.window_templates(origins or "[]")


guarded_constructor = core.guarded_constructor


def owned_windows(source, windows, excluded=(), *, origins=None, records=None):
    """Only retire local handles with one non-escaping creator in this project."""
    import json
    from ..frontend.recovery_ast import _worker_parser, _parser_input
    imported = set(excluded)
    candidates, record_candidates = core.window_candidates(windows, imported, records is not None)
    if not (candidates or record_candidates):
        return set()
    vm, _ = _worker_parser()
    result = dict(json.loads(vm.get("umsOwnedWindows")(_parser_input(source), json.dumps(candidates), json.dumps(sorted(excluded)))))
    if record_candidates:
        query = vm.get("umsRecordWindows")
        proven = query(_parser_input(source), json.dumps(record_candidates), json.dumps(sorted(excluded)))
        members, clocks = core.window_records(proven, imported)
        windows.update(members)
        records.update(members)
        result.update(clocks)
    if origins is not None:
        origins.update(result)
    return set(result)


def unused_windows(source, candidates, excluded):
    """Only slot writes contained in a single unreferenced editor action."""
    import json
    from ..frontend.recovery_ast import _query, _parser_input
    if not candidates or {"TimerWindowLastCreated", "TriggerCreate"}.intersection(excluded):
        return {}
    rows = _query("umsUnusedTimerWindows", _parser_input(source), json.dumps(sorted(candidates)),
                  json.dumps(sorted(excluded)))
    return {name: (owner, width) for name, owner, width in json.loads(rows)}


def close_releases(code, report):
    """Clear destroyed handles in game-only helper bodies and wait workers."""
    from ..frontend.recovery_ast import _analysis
    return core.close_releases(_analysis(), code, report)


class WindowPlan:
    """Resolve competing ownership claims before assigning a window codec."""

    def __init__(self, source, scripts, expanded):
        from ..frontend.recovery_ast import private_countdowns

        self.recipes = window_templates(source) if expanded else {}
        self.origins = {}
        self.records = {}
        self.owned = owned_windows(source, self.recipes, scripts.include_names,
                                   origins=self.origins, records=self.records)
        private = private_countdowns(source) if expanded else {}
        self.direct, self.timers = core.direct_windows(private, set(scripts.include_names))
        retired = private_countdowns(source, retire=True) if self.timers else {}
        self.retired, self.checked = core.checked_windows(self.direct, retired)
        self.idle = unused_windows(source, self.recipes.keys() - self.owned - self.direct.keys(),
                                   scripts.include_names | scripts.include_actions)
        self.layouts = {}
        self.clocks = {}

    def bind(self, startup_timers):
        self.clocks, self.layouts = core.window_startup(
            self.origins, self.recipes, set(startup_timers), set(self.records)
        )
