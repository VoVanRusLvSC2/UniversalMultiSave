"""Publish the native library dispatch plan only after all edits validate."""
from ..analysis.call_graph import current_effects
from ..frontend.recovery_ast import _analysis, tree_analysis
from ..native import core
from .entry import event_catalog
from .lifetimes import timed_models
from .pending_ui import scope


def lower(workers, code, source, first, candidates, report):
    plans = {
        handle: (plan.fn.kind, plan.fn.arguments, plan.fn.body,
                 plan.uses["TriggerExecute"], plan.uses["TriggerStop"])
        for handle, plan in candidates.items()
    }
    edits, rows, owners, declarations, install, callbacks, notes = core.lower_libraries(
        tree_analysis(), _analysis(), current_effects(), event_catalog, scope(source),
        code, [(owner, item[1]) for owner, item in workers.items()],
        first, plans, timed_models(),
    )
    accepted = dict(owners)
    for handle, plan in candidates.items():
        plan.owner = accepted.get(handle, 0)
    for owner, body in edits:
        name, _, steps, widths = workers[owner]
        workers[owner] = name, body, steps, widths
    for owner, name, body, steps, widths in rows:
        workers[owner] = name, body, steps, dict(widths)
    report.extend(notes)
    return declarations, install, callbacks
