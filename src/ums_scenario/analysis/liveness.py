"""Project Recovery subscript proofs onto the native control-flow graph."""
import json
from ..native import core

empty_handle = core.empty_handle


def live_after_wait(source, by_line=None):
    reads = core.live_after_wait(source)
    if by_line is not None:
        for line, names in reads.items():
            by_line.setdefault(line, set()).update(names)
    return set().union(*reads.values())


def refine_unit_cells(source, fields, sleep_lines, live, required):
    """Use only rows with a proof for every occurrence of the indexed root."""
    if not live:
        return
    aliases = core.cell_aliases(source, fields)
    if not aliases:
        return
    split = unit_cells(source, aliases)
    if split:
        analysis, roots = split
        live.update(core.refine_cells(analysis, roots, aliases, sleep_lines, live,
                                      {pc: set(names) for pc, names in required.items()}))


def unit_cells(source, aliases):
    """Provide one Recovery projection for the native allocation pass."""
    from ..frontend.recovery_ast import _parser_input, _worker_parser
    vm, _ = _worker_parser()
    split = json.loads(vm.get("umsUnitCells")(_parser_input(source), json.dumps(aliases)))
    return tuple(split) if split else None
