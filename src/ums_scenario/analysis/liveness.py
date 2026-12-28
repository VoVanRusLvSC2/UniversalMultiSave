"""Project Recovery subscript proofs onto the native control-flow graph."""
import re
from ..native import core

empty_handle = core.empty_handle


def live_after_wait(source, by_line=None):
    reads = core.live_after_wait(source)
    if by_line is not None:
        for line, names in reads.items():
            by_line.setdefault(line, set()).update(names)
    return set().union(*reads.values())


def refine_unit_cells(source, fields, sleep_lines, live, required):
    """Refine only proven constant subscripts. Keep a whole array on uncertainty."""
    import json
    from ..frontend.recovery_ast import _parser_input, _worker_parser

    cells = [var for var, slot in fields if "[" in var and re.fullmatch(r"uwDataunit\d+", slot)]
    if not cells or not live:
        return
    prefix = "umsLiveCell47_"
    while prefix in source:
        prefix += "_"
    aliases = {var: prefix + str(i) for i, var in enumerate(cells)}
    vm, _ = _worker_parser()
    split = json.loads(vm.get("umsUnitCells")(_parser_input(source), json.dumps(list(aliases.items()))))
    if not split:
        return
    analysis, roots = split
    by_line = {}
    try:
        live_after_wait(analysis, by_line)
    except ValueError:
        return
    for pc, names in live.items():
        reads = by_line.get(sleep_lines[pc])
        if reads is None:
            continue
        extra = required.get(pc, ())
        for root in roots:
            if root not in names or root in extra or root in reads:
                continue
            names.remove(root)
            names.update(var for var, name in aliases.items() if var.partition("[")[0] == root
                         and (name in reads or var in extra))
