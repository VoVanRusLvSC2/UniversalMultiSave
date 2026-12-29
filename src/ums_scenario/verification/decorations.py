"""Adapt Recovery evidence and packed tokens to the stock property verifier."""
from ..frontend.recovery_ast import index
from ..native import core


def bind(source, report, raw, links, displaced, includes):
    if not any(row.startswith("SplitChild48\tControl\t") for row in report):
        return {}
    facts = index(source)["widgets"].get("decorations", ())
    profiles, evidence = core.bind_decorations(
        [tuple(row) for row in facts], report, raw, links, set(displaced), set(includes))
    report.extend(evidence)
    return profiles


def describe(report, profiles):
    for i, change in core.describe_decorations(report, profiles):
        report[i] = change


def verify(words, ends, rows, raw, split):
    core.verify_stock(words, rows, raw, split, False)


def verify_forms(words, ends, rows, raw, split):
    core.verify_stock(words, rows, raw, split, True)
