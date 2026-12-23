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


def entry_values(name, owner, declarations, initial, actions, timers=(), rectangles=None):
    """Transfer the result of initializers once, before the first yield."""
    from .locals import array_indices
    from ..frontend.recovery_ast import _worker_parser, _parser_input
    import json

    if "(" not in initial:
        return initial
    vm, _ = _worker_parser()
    source = "bool Entry(){\n"+declarations+"\n"+initial+"\n}"
    parsed = vm.get("umsEntryAssignments")(_parser_input(source))
    if not parsed or not name.startswith("gt_"):
        raise ValueError("dynamic local initializer")
    if rectangles is not None and "RegionRect" in initial:
        both = source + "\nbool Worker(){\n"+actions+"\n}"
        rectangles.update(json.loads(vm.get("umsEntryRectangles")(_parser_input(both)) or "[]"))
    uses = {t.text for t in tokens(actions)}
    result = []
    for var, (kind, dims) in json.loads(parsed):
        if var not in uses:
            continue
        if kind=="region" and rectangles and var in rectangles and not dims:
            pass
        elif kind=="timer" and var in timers and not dims:
            pass
        elif kind not in TYPES.keys() | {"playergroup"} or any(not n.isdecimal() for n in dims):
            raise ValueError("dynamic local initializer")
        shape = "".join(f"[{n}]" for n in dims)
        for suffix in array_indices(shape) if dims else [""]:
            index = "" if not result else "_" + str(len(result))
            result.append(f"{var}{suffix}=uwEntry{owner}{index};")
    return "\n".join(result)


def entry_bridge(worker, owner):
    """Copy all arguments before the worker starts. No yield until the local copy."""
    declarations = []
    assigns = []
    for var, slot in re.findall(rf"(?m)^        (\w+(?:\[\d+\])*)=(uwEntry{owner}(?:_\d+)?);$", worker):
        base = var.partition("[")[0]
        rank = var.count("[")
        match = re.search(rf"(?m)^\s*(\w+)(?:\[\d+\]){{{rank}}}\s+{base}\s*;", worker)
        if not match or match[1] not in TYPES.keys() | {"playergroup", "timer", "region"}:
            raise ValueError("invalid prologue transfer")
        declarations.append(f"{match[1]} {slot};\n")
        assigns.append(f"{slot}={var}; ")
    return "".join(declarations) + worker, "".join(assigns) + f"UMSW_Run{owner}();"


def entry_only_timer(actions):
    """A read before the first suspension and outside every loop never replays."""
    from ..analysis.call_graph import wait_calls
    if "EventTimer" not in actions:
        return False
    first = min((line for _,line in wait_calls(actions)), default=0)
    if first == 0:
        return False
    found = False
    for token in tokens(actions):
        if token.text in ("while", "for", "do"):
            first = min(first, token.line)
        if token.text == "EventTimer":
            if token.line >= first:
                return False
            found = True
    return found


def event_values(actions, direct_timer=False):
    """Capture a typed response once. Never evaluate arbitrary event arguments early."""
    fields = {}
    patches = []
    for call in calls(actions):
        if not call.name.startswith("Event"):
            continue
        if direct_timer and call.name == "EventTimer" and not call.args:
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


def guarded_entry(fn):
    """Keep author initialization and conditions together on fresh calls."""
    from ..frontend.recovery_ast import _worker_parser, _parser_input
    import json
    params = [t.text for t in tokens(fn.arguments)]
    if fn.kind!="bool" or len(params)!=5 or params[0]!="bool" or params[2:4]!=[",","bool"]:
        raise ValueError("unexpected callback parameters")
    check,run=params[1],params[4]
    vm,_=_worker_parser()
    parsed=vm.get("umsGuardedEntry")(_parser_input("bool Test(){\n"+fn.body+"\n}"),check,run)
    if not parsed:
        raise ValueError("unresolved callback initialization")
    decl,init,conditions,tail=json.loads(parsed)
    # Recovery includes trailing trivia in stmt.end. Do not treat an editor
    # comment after the last store as a second action boundary.
    end=max((t.end for t in tokens(init)), default=0)
    init=init[:end]
    if not any(t.text=="(" for t in tokens(init)):
        raise ValueError("no dynamic initializer")
    if not re.search(r"return\s+true\s*;\s*$",clean(tail)):
        raise ValueError("custom return value")
    if any(t.text in {check,run} for t in tokens(tail)):
        raise ValueError("invocation flags inside actions")
    body="\n".join((decl,"// Variable Initialization",init,"// Actions",
                     "if (!runActions) {return true;}",tail))
    return body,(decl,init,conditions,check,run)


def dispatch_entry(worker,owner,parts):
    """Resume via the original trigger, skipping even event-only initializers."""
    decl,init,conditions,check,run=parts
    worker,invoke=entry_bridge(worker,owner)
    return worker+"\n"+f"""bool UMSW_Enter{owner}(bool {check},bool {run}) {{
{decl}
    if (!{check} && {run} && uwHead[{owner}]>0) {{ return UMSW_Run{owner}(); }}
{init}
{conditions}
    if (!{run}) {{ return true; }}
    {invoke}
    return true;
}}
"""


def bank_barriers(actions):
    """Match bank joins on canonical statements after argument lowering."""
    if "BankWait" not in actions:
        return {}
    import json
    from ..frontend.recovery_ast import _worker_parser
    vm, _ = _worker_parser()
    pairs = vm.get("umsBankBarriers")("bool Test(){\n"+actions+"\n}")
    return dict(json.loads(pairs)) if pairs else {}
