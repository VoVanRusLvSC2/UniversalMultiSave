"""SC2 5.0.17.98745 TriggerLibs names with a static path to a suspension.

Generated from audit-actions.py Libraries.csv. Includes calls through helpers
and conditional TriggerExecute. These are conservative guards, not replay instructions.
"""

from ..native import core

LIBRARY_WAITS = frozenset(core.LIBRARY_WAITS.split())
NATIVE_WAITS = frozenset(core.NATIVE_WAITS.split())
