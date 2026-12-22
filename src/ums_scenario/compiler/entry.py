"""Move GUI-local values into a worker once, without re-running the prologue."""
import re

from ..frontend.calls import calls
from ..parser.lexer import tokens
from ..source import TYPES, clean

# Integer response types can represent handles rather than plain values.
# These need an explicit rebind strategy before they can cross a yield.
OPAQUE_IDS = {"EventConversation", "EventConversationReply", "EventCutsceneId",
              "EventPurchaseMade", "EventUnitInventoryItemContainer"}
PLAYER_EVENTS = {
    "EventPlayer", "EventUnitDamageSourcePlayer", "EventUnitOwnerNew",
    "EventUnitOwnerOld", "EventUnitHealLaunchPlayer", "EventResourceTradeRecipient",
    "EventPlayerEffectUsedUnitOwner", "EventPingUnitControlPlayer", "EventPingUnitUpkeepPlayer",
}


def response_types():
    """Use a response only if the editor and SDK agree on its entire signature."""
    from ..frontend.recovery_ast import SDK
    import json
    catalog = json.loads((SDK.parents[1] / "catalog/signatures.json").read_text("utf8"))
    return {name: tuple(row["sdk"]) for name, row in catalog.items()
            if name.startswith("Event") and name not in OPAQUE_IDS and row.get("sdk")
            and row["sdk"] == row.get("editor97563") and row["sdk"][0] in TYPES.keys() | {"region"}}


RESPONSES = response_types()


def is_player_response(var):
    return var.startswith("uw") and var[2:].partition("_")[0] in PLAYER_EVENTS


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
        signature = RESPONSES.get(call.name)
        if not signature or len(signature) != len(call.args)+1:
            raise ValueError(f"unsupported event context {call.name}")
        suffix = ""
        for arg, expected in zip(call.args, signature[1:]):
            if expected == "bool" and arg in ("true", "false"):
                suffix += "_" + arg
            elif expected == "int" and re.fullmatch(r"[0-9]{1,9}|c_[A-Za-z0-9_]+", arg):
                suffix += "_" + arg
            else:
                raise ValueError(f"non-constant event argument {call.name}")
        kind = signature[0]
        var = "uw" + call.name + suffix
        fields[var] = kind, var, call.name + "(" + ",".join(call.args) + ")"
        patches.append((call.start, call.end, var))
    for start, end, var in reversed(patches):
        actions = actions[:start] + var + actions[end:]
    return actions, list(fields.values())
