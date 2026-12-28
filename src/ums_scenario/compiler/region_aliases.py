"""Certify nullable external aliases only when all their consumers are readers."""
import json
from ..native import core


def prove(state, sources):
    candidates = {n: ids for n, ids in state.static_refs.items()
                  if ids and all(isinstance(i, int) for i in ids)}
    if not candidates or not state.library_graph.providers:
        return
    from ..frontend.recovery_ast import _worker_parser, _parser_input
    source = "\n".join([*state.library_graph.providers.values(), *sources])
    vm, _ = _worker_parser()
    observed = json.loads(vm.get("umsReadOnlyAreas")(_parser_input(source), json.dumps(sorted(candidates))) or "{}")
    for name, ids in candidates.items():
        if sorted(set(observed.get(name) or ())) == list(ids) and set(ids) <= set(state.region_ids):
            state.area_aliases.add(name)


def verdict(name, ids, report):
    report.append(f"RegionAlias50\tregion\t{name}\t" + ",".join(map(str, ids)))
    report.append(f"Supported\tregion\t{name}\tNullable placed alias, {len(ids)} targets, independent ID and offset readback")


def witness(name, ids, checks, key_line):
    stmt, guards = core.area_witness(name, ids, key_line)
    checks.extend(guards)
    return stmt
