"""Recognize compatible timer window constructors across map restarts."""

from ..native import core
from ..frontend.recovery_ast import _analysis


def window_templates(code):
    return core.window_templates(_analysis(), code)


guarded_constructor = core.guarded_constructor


def owned_windows(source, windows, excluded=(), *, origins=None, records=None):
    owners, members = core.window_origins(
        _analysis(), source, windows, set(excluded), records is not None,
    )
    if records is not None:
        windows.update(members)
        records.update(members)
    if origins is not None:
        origins.update(owners)
    return set(owners)


def unused_windows(source, candidates, excluded):
    return core.idle_windows(_analysis(), source, set(candidates), set(excluded))


def close_releases(code, report):
    """Clear destroyed handles in game-only helper bodies and wait workers."""
    return core.close_releases(_analysis(), code, report)


class WindowPlan:
    """Resolve competing ownership claims before assigning a window codec."""

    def __init__(self, source, scripts, expanded):
        (self.recipes, self.origins, self.records, self.direct, self.timers,
         self.retired, self.checked, self.idle) = core.timer_windows(
            _analysis(), source if expanded else "",
            set(scripts.include_names), set(scripts.include_actions),
        )
        self.owned = set(self.origins)
        self.layouts = {}
        self.clocks = {}

    def bind(self, startup_timers):
        self.clocks, self.layouts = core.window_startup(
            self.origins, self.recipes, set(startup_timers), set(self.records)
        )
