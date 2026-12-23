"""Read dependency effects without modifying external libraries or leaking between maps."""

import os
import sys
from collections import Counter
from contextvars import ContextVar
from functools import wraps
from inspect import signature
from pathlib import Path

from .call_graph import DEPENDENCY_WAITS, NATIVE_WAITS, functions, suspending
from .library_effects import LIBRARY_WAITS

SOURCES = ContextVar("ums_source_definitions", default={})


def library_helpers():
    """Only specialize functions with one unambiguous implementation."""
    return SOURCES.get()


def helper_sources(definitions, blocked):
    """Keep local overrides and opaque or ambiguous calls out of specialization."""
    indexed = {}
    duplicates = set()
    for fn in definitions:
        if fn.name not in blocked or fn.name.startswith(
            ("UMS", "libA55E0401_", "ums_")
        ):
            continue
        if fn.name in NATIVE_WAITS or fn.name == "TriggerExecute":
            continue
        value = (fn.kind, fn.arguments, fn.body)
        if indexed.setdefault(fn.name, value) != value:
            duplicates.add(fn.name)
    return {k: v for k, v in indexed.items() if k not in duplicates}


def dependency_scope(method):
    """Propagate waits across supplied dependency folders for this conversion only."""
    parameters = signature(method)

    @wraps(method)
    def run(*args, **kwargs):
        roots = parameters.bind(*args, **kwargs).arguments.get("dependencies", ())
        explicit = tuple(roots)
        roots = ()
        if not os.environ.get("UMS_GALAXY_SOURCES"):
            # Optional, local-only configuration alongside the program. Never read paths from a map.
            base = (
                Path(sys.executable).parent
                if getattr(sys, "frozen", False)
                else Path(__file__).resolve().parents[2]
            )
            config = base / "ums-sources.txt"
            if config.is_file():
                roots = tuple(
                    base / row.strip()
                    for row in config.read_text("utf-8-sig").splitlines()
                    if row.strip() and not row.startswith("#")
                )
        if not roots and os.environ.get("UMS_GALAXY_SOURCES"):
            roots = tuple(
                Path(p) for p in os.environ["UMS_GALAXY_SOURCES"].split(os.pathsep) if p
            )
        roots = tuple(dict.fromkeys((*roots, *explicit)))
        if not roots:
            return method(*args, **kwargs)
        definitions = []
        for root in roots:
            root = Path(root).resolve(strict=True)
            if not root.is_dir():
                raise ValueError(
                    f"Expected dependency folder containing Galaxy source: {root}"
                )
            for path in sorted(root.rglob("*")):
                if (
                    path.suffix.casefold() != ".galaxy"
                    or not path.is_file()
                    or not path.resolve().is_relative_to(root)
                ):
                    continue
                try:
                    definitions.extend(functions(path.read_text("utf-8-sig")))
                except ValueError as exc:
                    raise ValueError(
                        f"Cannot analyse dependency {path.name}: {exc}"
                    ) from exc
        if not definitions and method.__name__ != "coverage":
            raise ValueError("No readable Galaxy function bodies in dependency folders")
        blocked = suspending(definitions)
        guard = DEPENDENCY_WAITS.set(frozenset(blocked) | DEPENDENCY_WAITS.get())
        bodies = SOURCES.set(helper_sources(definitions, blocked))
        from .region_readers import DEPENDENCY_FUNCTIONS
        definitions_token = DEPENDENCY_FUNCTIONS.set(tuple(definitions))
        try:
            return method(*args, **kwargs)
        finally:
            DEPENDENCY_FUNCTIONS.reset(definitions_token)
            SOURCES.reset(bodies)
            DEPENDENCY_WAITS.reset(guard)

    return run


def effect_report(text):
    """Count potential boundary calls separately from actual resumable sites."""
    extra = DEPENDENCY_WAITS.get()
    counts = Counter(
        name
        for fn in functions(text)
        if not fn.name.startswith(("ums_", "libA55E0401_"))
        for name, _ in fn.waits
        if name in LIBRARY_WAITS or name in extra
    )
    return "".join(
        f"LibraryEffect\t{count}\t{name}\tPossible suspension via {'dependency' if name in extra else 'SC2'}\n"
        for name, count in sorted(counts.items())
    )


def library_cinema(source):
    """Enable cinematic runtime support for reachable library procedures only."""
    import re

    from ..source import clean

    bodies = library_helpers()
    if not bodies:
        return False

    def calls(code):
        return set(re.findall(r"\b(\w+)\s*\(", clean(code)))

    seen = set()
    pending = list(calls(source) & bodies.keys())
    while pending:
        name = pending.pop()
        if name in seen:
            continue
        seen.add(name)
        nested = calls(bodies[name][2])
        if "WaitForCutsceneToEnd" in nested or any(
            n.startswith("CutsceneCreate") for n in nested
        ):
            return True
        pending.extend((nested & bodies.keys()) - seen)
    return False
