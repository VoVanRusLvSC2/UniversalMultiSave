"""Move GUI-local values into a worker once, without re-running the prologue."""
import re

from ..frontend.calls import calls
from ..parser.lexer import tokens
from ..source import TYPES, clean

EVENTS = {
    "EventPlayer": "int", "EventDialogControl": "int", "EventUnit": "unit",
    "EventUnitInventoryItem": "unit", "EventCutsceneBookmark": "string",
    "EventUnitDamageAmount": "fixed", "EventUnitDamageSourceUnit": "unit",
    "EventUnitDamageEffect": "string", "EventUnitTarget": "unit",
    "EventUnitTargetPoint": "point", "EventUnitTargetUnit": "unit",
    "EventUnitAbilityStage": "int", "EventUnitBehaviorChange": "int",
}


def entry_values(name, owner, declarations, initial, actions):
    """Only plain assignments to declared locals can be copied this way.

    GUI initializers have already executed, including calls with side effects.
    The original declaration block stays intact in the editor and in Galaxy.
    """
    if "(" not in initial:
        return initial
    known = dict((var, kind) for kind, var in re.findall(
        r"(?m)^\s*(\w+)\s+(lv_\w+)\s*;", clean(declarations)))
    values = []
    statement = []
    for token in tokens(initial):
        if token.text != ";":
            statement.append(token.text)
            continue
        if len(statement) < 3 or statement[1] != "=" or statement[0] not in known:
            raise ValueError("dynamic local initializer")
        var = statement[0]
        if var not in values:
            values.append(var)
        statement.clear()
    if statement or not values:
        raise ValueError("dynamic local initializer")
    uses = {t.text for t in tokens(actions)}
    result = []
    for var in values:
        if var not in uses:
            continue
        if known[var] not in TYPES.keys() | {"playergroup"} or not name.startswith("gt_"):
            raise ValueError("dynamic local initializer")
        index = "" if not result else "_" + str(len(result))
        result.append(f"{var}=uwEntry{owner}{index};")
    return "\n".join(result)


def entry_bridge(worker, owner):
    """Copy all arguments before the worker starts. No yield until the local copy."""
    declarations = []
    assigns = []
    for var, slot in re.findall(rf"(?m)^        (lv_\w+)=(uwEntry{owner}(?:_\d+)?);$", worker):
        match = re.search(rf"(?m)^\s*(\w+)\s+{var}\s*;", worker)
        if not match or match[1] not in TYPES.keys() | {"playergroup"}:
            raise ValueError("invalid prologue transfer")
        declarations.append(f"{match[1]} {slot};\n")
        assigns.append(f"{slot}={var}; ")
    return "".join(declarations) + worker, "".join(assigns) + f"UMSW_Run{owner}();"


def event_values(actions):
    """Capture a typed response once. Never evaluate arbitrary event arguments early."""
    fields = {}
    patches = []
    for call in calls(actions):
        if not call.name.startswith("Event"):
            continue
        if call.name in EVENTS and not call.args:
            kind, suffix = EVENTS[call.name], ""
        elif call.name == "EventChatMessage" and call.args in (("true",), ("false",)):
            kind, suffix = "string", "_" + call.args[0]
        else:
            raise ValueError("unsupported event context")
        var = "uw" + call.name + suffix
        fields[var] = kind, var, call.name + "(" + ",".join(call.args) + ")"
        patches.append((call.start, call.end, var))
    for start, end, var in reversed(patches):
        actions = actions[:start] + var + actions[end:]
    return actions, list(fields.values())
