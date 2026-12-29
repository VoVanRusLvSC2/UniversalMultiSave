"""Typed UI evidence during migration of the compiler's TSV diagnostics.

The same report slot can be refined by several passes. Carry its proof on
the slot itself so replacements retire it and deleting earlier diagnostics
cannot make a stale integer index point at a different field.
"""
from enum import Enum, auto


class Origin(Enum):
    BUILDER = auto()
    ISOLATED = auto()
    LIVE_CHILD = auto()
    REBUILD_CHILD = auto()
    REGISTERED_CONTROL = auto()
    REGISTERED_DIALOG = auto()


class Candidate(str):
    """Expose the legacy TSV view to existing report consumers only."""

    def __new__(cls, origin: Origin, path: str, reason: str):
        kind = "Dialog" if origin in (Origin.BUILDER, Origin.ISOLATED, Origin.REGISTERED_DIALOG) else "Control"
        row = super().__new__(cls, f"Partial\t{kind}\t{path}\t{reason}")
        row.origin = origin
        row.path = path
        return row


def registered(path, kind):
    origin = Origin.REGISTERED_CONTROL if kind == "Control" else Origin.REGISTERED_DIALOG
    return Candidate(origin, path, "AST registered instances. See WidgetFactory for available recreation.")


def window(path, *, isolated=False):
    if isolated:
        return Candidate(Origin.ISOLATED, path, "AST isolated UI lifetime, live properties only")
    return Candidate(Origin.BUILDER, path, "UI-only builder and live controls")


def slots(report, *origins):
    """Ambiguous ownership never qualifies a field for promotion."""
    matches = {}
    duplicates = set()
    for i, row in enumerate(report):
        if isinstance(row, Candidate):
            if row.path in matches:
                duplicates.add(row.path)
            matches[row.path] = i
    for path in duplicates:
        del matches[path]
    return {path: i for path, i in matches.items() if report[i].origin in origins}
