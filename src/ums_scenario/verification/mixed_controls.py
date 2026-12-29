"""Apply a complete native slot plan only after all click counts agree."""
from ..native import core


contracts = core.mixed_contracts
verify = core.verify_mixed


def bind(facts, path, parent, native, effects, report, graph, routes):
    edits = core.bind_mixed(facts, path, parent, native, effects, report, routes)
    if edits is None:
        return False
    graph.built[path] = native, parent, "Raw48"
    report.extend(edits)
    return True
