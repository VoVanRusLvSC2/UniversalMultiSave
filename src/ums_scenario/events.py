"""Apply native event edits without invalidating retained editor nodes."""
import xml.etree.ElementTree as ET

from . import editor_transaction as editor
from .frontend.recovery_ast import _analysis
from .native import core

ai_workers = core.ai_workers


def bind_attack_clocks(root, code, *, script_entry=None, clock_keys=None):
    if "TriggerAddEventTimePeriodic" not in code and "TriggerAddEventTimeElapsed" not in code:
        return code, "", ""
    xml = "" if script_entry else editor.snapshot(root)
    edited, runtime, report, updates, additions, keys = _analysis().bind_clocks(
        code, xml, script_entry or None)
    if updates:
        # Resolve all old ordinals before detaching the first event.
        elements = [node for node in root if isinstance(node.tag, str)]
        pending = []
        for i, j, value in updates:
            parent = elements[i]
            child = [node for node in parent if isinstance(node.tag, str)][j]
            pending.append((parent, child, value))
        extra = ET.fromstring("<Edits>" + additions + "</Edits>")
        for parent, child, value in pending:
            if value is None:
                parent.remove(child)
            else:
                child.set("Id", value)
        root.extend(extra)
    if clock_keys is not None:
        clock_keys.update(keys)
    return edited, runtime, report


def _binding_sites(text, snippet=False):
    """Expose the native coordinates for editor diagnostics."""
    from .frontend.recovery_ast import _analysis
    return [
        (start, end, (name.removeprefix("TriggerAddEvent"), args[0], tuple(args[1:])))
        for start, end, name, args in _analysis().binding_sites(text, snippet)
    ]


def bind_events(root, code):
    edited, runtime, report, changes = _analysis().bind_events(code, editor.snapshot(root))
    editor.apply(root, (), changes)
    return edited, runtime, report
