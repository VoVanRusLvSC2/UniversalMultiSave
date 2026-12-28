"""SC2 5.0.17.98745 TriggerLibs names with a static path to a suspension.

Generated from audit-actions.py Libraries.csv. Includes calls through helpers
and conditional TriggerExecute. These are conservative guards, not replay instructions.
"""

from pathlib import Path
from ..native import core


def _catalog(kind):
    if core is not None:
        text = getattr(core, kind + "_WAITS")
    else:
        folder = Path(__file__).resolve().parents[3] / "rust/galaxy/src"
        text = (folder / (kind.lower() + "_waits.txt")).read_text("utf-8")
    return frozenset(text.split())


LIBRARY_WAITS = _catalog("LIBRARY")
NATIVE_WAITS = _catalog("NATIVE")
