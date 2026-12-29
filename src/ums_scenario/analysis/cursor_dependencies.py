"""Explain unresolved dialog cursor lifetimes using available dependency ASTs.

These paths are diagnostic. Even a function with no calls can mutate globals,
so absence of a witness never grants permission to replay a constructor.
"""
from ..native import core


def add_library(graph, library, tree):
    graph.update(core.cursor_library(library, set(graph), tree))


witness = core.cursor_witness


def describe(facts, graph, report):
    if not facts.get("cursorRequirements"):
        return (), ()
    notes, required, candidates = core.cursor_evidence(facts, graph, report)
    report.extend(notes)
    return required, candidates
