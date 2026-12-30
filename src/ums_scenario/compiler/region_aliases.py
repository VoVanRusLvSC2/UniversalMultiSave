"""Certify nullable external aliases only when all their consumers are readers."""
from ..native import core


def prove(state, sources):
    candidates = {n: ids for n, ids in state.static_refs.items()
                  if ids and all(isinstance(i, int) for i in ids)}
    if not candidates or not state.library_graph.providers:
        return
    from ..frontend.recovery_ast import _analysis
    state.area_aliases.update(_analysis().read_only_areas(
        [*state.library_graph.providers.values(), *sources], candidates, list(state.region_ids)))


def verdict(name, ids, report):
    report.extend(core.area_notes(name, ids))


def witness(name, ids, checks, key_line):
    stmt, guards = core.area_witness(name, ids, key_line)
    checks.extend(guards)
    return stmt
