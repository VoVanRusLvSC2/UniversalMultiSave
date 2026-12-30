"""Bind one native dependency inventory to a conversion and its nested passes."""
import os
import sys
from contextvars import ContextVar
from dataclasses import dataclass
from functools import wraps
from inspect import signature
from pathlib import Path

from ..native import core
from .call_graph import DEPENDENCY_WAITS, Function, current_effects
from ..frontend.recovery_ast import tree_analysis


@dataclass(frozen=True)
class Libraries:
    roots: tuple
    files: tuple
    definitions: tuple
    helpers: dict
    cinema: set


_ACTIVE = ContextVar("ums_libraries", default=None)


def library_helpers():
    scope = _ACTIVE.get()
    return scope.helpers if scope else {}


def dependency_files():
    scope = _ACTIVE.get()
    return scope.files if scope else ()


def dependency_scope(method):
    """Reuse the exact source snapshot for audit, conversion and script-only staging."""
    parameters = signature(method)

    @wraps(method)
    def run(*args, **kwargs):
        bound = parameters.bind(*args, **kwargs)
        explicit = tuple(map(Path, bound.arguments.get("dependencies", ())))
        current = _ACTIVE.get()
        if current is not None and current.roots == explicit:
            if not current.definitions and method.__name__ not in {"coverage", "analyze"}:
                raise ValueError("No readable Galaxy function bodies in dependency folders")
            bound.arguments["dependencies"] = explicit
            return method(*bound.args, **bound.kwargs)

        base = (Path(sys.executable).parent if getattr(sys, "frozen", False)
                else Path(__file__).resolve().parents[2])
        roots, files = core.dependency_sources(base, os.getenv("UMS_GALAXY_SOURCES"), list(explicit))
        if not roots:
            return method(*args, **kwargs)
        from .region_readers import DEPENDENCY_FUNCTIONS
        indexed, blocked, helpers, cinema = core.library_index(
            tree_analysis(), current_effects(), [(name, text) for _, name, text in files]
        )
        if not indexed and method.__name__ not in {"coverage", "analyze"}:
            raise ValueError("No readable Galaxy function bodies in dependency folders")
        scope = Libraries(tuple(map(Path, roots)), tuple(files),
                          tuple(Function(*row) for row in indexed), dict(helpers), cinema)
        bound.arguments["dependencies"] = scope.roots
        guard = DEPENDENCY_WAITS.set(frozenset(blocked) | DEPENDENCY_WAITS.get())
        token = _ACTIVE.set(scope)
        definitions_token = DEPENDENCY_FUNCTIONS.set(scope.definitions)
        try:
            return method(*bound.args, **bound.kwargs)
        finally:
            DEPENDENCY_FUNCTIONS.reset(definitions_token)
            _ACTIVE.reset(token)
            DEPENDENCY_WAITS.reset(guard)

    return run


def effect_report(text):
    if "{" not in text:
        return ""
    return core.library_report(tree_analysis(), current_effects(), text, set(DEPENDENCY_WAITS.get()))


def library_cinema(source):
    scope = _ACTIVE.get()
    if not scope or not scope.cinema:
        return False
    return core.library_cinema(tree_analysis(), current_effects(), source, scope.cinema)
