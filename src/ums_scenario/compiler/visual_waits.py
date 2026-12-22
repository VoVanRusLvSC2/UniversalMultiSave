"""Preserve the wait boundary and the target of an animated control."""

import re

from ..source import arguments, clean


def lower_blocking_fades(actions):
    """Expose the wait inside a literal-duration native fade to the scheduler."""
    changes = []
    for call in re.finditer(r"(?m)^([ \t]*)CinematicFade\(([^\n;]*)\);", clean(actions)):
        args = arguments(actions[call.start(2):call.end(2)])
        if len(args) != 6 or args[-1] != "true":
            continue
        duration = args[1]
        if not re.fullmatch(r"[0-9]+(?:\.[0-9]+)?", duration) or float(duration) <= 0:
            continue
        args[-1] = "false"
        code = f"{call[1]}CinematicFade({', '.join(args)});\n{call[1]}Wait({duration}, c_timeGame);"
        changes.append((call.start(), call.end(), code))
    for start, end, code in reversed(changes):
        actions = actions[:start] + code + actions[end:]
    return actions


def pin_scroll_controls(actions, declarations):
    """Keep the original anonymous label in a suspended position-only loop."""
    masked = clean(actions)
    edits = []
    # Only canonical single-block loops. A loop creating new controls must
    # continue consulting the engine's last-created value on each iteration.
    for loop in re.finditer(r"(?m)^[ \t]*(?:for|while)\s*\([^\n{}]+\)\s*\{([^{}]*)\}", masked):
        body = loop[1]
        if not re.search(r"\bWait\s*\(", body):
            continue
        if not re.search(r"\b(?:UMSX_)?DialogControlSetPosition\s*\(\s*DialogControlLastCreated\(\)", body):
            continue
        calls = set(re.findall(r"\b(\w+)\s*\(", body))
        if calls - {"DialogControlSetPosition", "UMSX_DialogControlSetPosition",
                    "DialogControlLastCreated", "PlayerGroupAll", "Wait"}:
            continue
        name = f"uwScrollControl{loop.start()}"
        if name in masked or name in declarations:
            continue
        declarations += "\nint " + name + ";\n"
        edits.append((loop.start(), loop.start(), name + "=DialogControlLastCreated();\n"))
        for ref in re.finditer(r"\bDialogControlLastCreated\(\)", body):
            edits.append((loop.start(1)+ref.start(), loop.start(1)+ref.end(), name))
    for start, end, value in reversed(edits):
        actions = actions[:start] + value + actions[end:]
    return actions, declarations
