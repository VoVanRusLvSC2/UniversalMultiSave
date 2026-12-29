"""Apply Rust's ordered dialog plan to the remaining legacy emitter objects."""
from .ui_candidates import Origin, slots
from ..native import core


def _apply(graph, builders, report, lines, checks, fields=(), isolated=False, reserved=(), claims=None):
    inputs = (slots(report, Origin.BUILDER), slots(report, Origin.ISOLATED), set(reserved),
              bool(graph.builder_surfaces) or any("bool UMSF49_WindowRecord(" in line for line in lines))
    added, families, code, notes, validators, edits = core.builder_surfaces(
        graph, builders, inputs, list(fields), isolated, claims
    )
    graph.builder_surfaces.update(added)
    lines.extend(code)
    checks.extend(validators)
    for index, row in edits:
        report[index] = row
    report.extend(notes)
    return families


def _fields(rows):
    return (path for path, kind, dims in rows if kind == "Dialog" and not dims)


def bind(graph, rows, builders, report, lines, checks):
    _apply(graph, builders, report, lines, checks, _fields(rows))


def bind_isolated(graph, rows, builders, report, lines, checks, reserved):
    _apply(graph, builders, report, lines, checks, _fields(rows), True, reserved)


def bind_conditional(candidates, graph, private, children, includes, report, triggers, lines, checks,
                     *, retained=None, builders=()):
    claims = dict(candidates=candidates, retained=retained or {}, private=private,
                  children=children, includes=includes, triggers=triggers, report=report)
    certified = {}
    for path in _apply(graph, builders, report, lines, checks, claims=claims):
        callback, trigger, members, *_ = candidates[path] if path in candidates else retained[path]
        graph.conditional_children[path] = tuple(members)
        private.add(path)
        certified[path] = (callback, trigger, members)
    return certified
