"""Adapt staged worker evidence to the native image-family compiler."""
from .ui_candidates import Origin, slots as candidate_slots
from ..frontend.recovery_ast import _analysis
from ..native import core


def _frames(staged, triggers):
    for owner, cases in staged.staged_images.items():
        trigger, edges = staged[owner]
        steps, slots = staged.frames[owner]
        callback = triggers.get(trigger)
        if cases and callback and len(edges) == len(steps):
            yield owner, callback, edges, steps, slots, cases


def bind(source, scripts, triggers, builders, rows, report, excluded, conflicts=(), *,
         graph=None, startup=(), private=None, children=None, lines=None, checks=None):
    staged = scripts.staged_bindings
    if not getattr(staged, "staged_images", None):
        return {}
    frames = list(_frames(staged, triggers))
    if not frames:
        return {}
    sizes = {path: int(dims[0][1]) for path, kind, dims in rows
             if kind == "Control" and len(dims) == 1 and str(dims[0][1]).isdecimal()}
    filters = (set(builders), set(scripts.include_names), set(excluded), set(conflicts),
               set(graph.edges) if graph else set(), set(startup))
    pending = {}
    if graph is not None:
        pending = {name: index for name, index in candidate_slots(report, Origin.BUILDER).items()
                   if name not in private and name not in graph.windows}
    parents = {name: spec[0] for name, spec in (children or {}).items() if spec and spec[0] in pending}
    cells, sequences, defaults, notes, gates, windows, code = core.staged_images(
        _analysis(), source, frames, sizes, (filters, (pending, parents)), report
    )
    # Untouched rows carry typed provenance for the remaining UI passes.
    for index, row in enumerate(report):
        if row != notes[index]:
            report[index] = notes[index]
    report.extend(notes[len(report):])
    if graph is not None:
        graph.image_sequences = {parent: tuple(members) for parent, members in sequences}
        graph.image_defaults = {path: (size, empty) for path, size, empty in defaults}
        checks.extend(gates)
        lines.extend(code)
        for parent, siblings in windows:
            private.add(parent)
            graph.image_windows.add(parent)
            graph.private_windows[parent] = tuple(siblings)
    return {path: tuple(members) for path, members in cells}


idle_guard = core.image_unused


def emit(cells, path, value, save, stmt, output, defaults=None):
    stmt, checks, stock = core.image_cells(cells, path, value, save, stmt, defaults)
    output.checks.extend(checks)
    output.stock_checks.extend(stock)
    return stmt


def order_rows(rows, sequences):
    """Move only participating controls, sharing one loop between window families."""
    from ..analysis.ui_order import reorder

    dependencies = ((later, (earlier,)) for members in sequences.values()
                    for earlier, later in zip(members, members[1:]))
    return reorder(rows, dependencies, preserve_valid=False)
