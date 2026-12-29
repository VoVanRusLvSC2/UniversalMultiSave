"""Adapt the editor's Recovery tree and packed stream to the same route schema."""
from ..frontend.recovery_ast import index
from ..native import core

indexed_path = core.indexed_path
_resumed_local_hits = core.resumed_local_hits


def describe(source, triggers, controls, report, projected=()):
    facts = index(source).get("widgets", {})
    report.extend(core.click_report(facts, triggers, set(controls), set(projected), False))


def describe_children(source, triggers, children, report):
    facts = index(source).get("widgets", {})
    report.extend(core.click_report(facts, triggers, set(children), set(), True))


def verify_click_routes(stream, ends, rows):
    """The native verifier pairs delimiters on this exact immutable token stream."""
    return core.verify_click_routes(stream, rows)
