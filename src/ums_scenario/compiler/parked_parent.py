"""Pin the shared window of a suspended startup UI builder."""
from bisect import bisect_left
from functools import lru_cache
import json
import re

from ..frontend import recovery_ast as recovery
from ..frontend.query_cache import RecoveryQueries
from ..templates import galaxy


@lru_cache(maxsize=1)
def _parser():
    # Keep this rare proof independent of ordinary worker and project caches.
    js = (recovery.SDK / "parked_parent.js").read_text(encoding="utf-8")
    bundle = "\n".join((*recovery._sdk_chunks(), js))
    return RecoveryQueries(bundle, True)


@lru_cache(maxsize=1)
def _catalog():
    core = json.loads(recovery._signatures())["core"]
    names = """
        DialogCreate Wait DialogLastCreated DialogControlLastCreated
        DialogSetImageVisible DialogSetFullscreen PlayerGroupActive PlayerGroupNextPlayer
        PlayerGroupAll PlayerGroupSingle DialogControlSetVisible DialogControlSetEnabled
        DialogControlSetSize DialogControlSetPosition libNtve_gf_CreateDialogItemImage
        libNtve_gf_CreateDialogItemButton libNtve_gf_CreateDialogItemLabel
        libNtve_gf_CreateDialogItemCheckBox DialogControlCreate StringExternal
        StringToText Color ColorWithAlpha
    """
    return json.dumps([[name, len(core[name])-1] for name in names.split() if name in core])


def pin(actions, source, worker=1):
    if (not source or any(n in source for n in ("uwHost50","UMSW50_Parent","DialogDestroyAll("))
            or not all(n in actions for n in ("Wait(", "DialogLastCreated(", "PlayerGroupNextPlayer("))):
        return actions, ()
    prefix = "void Body(){\n"
    body = prefix + actions + "\n}"
    masked = recovery._parser_input(body)
    plan = _parser().get("umsParkedParent")(
        masked, recovery._parser_input(source), _catalog())
    if not plan:
        return actions, ()
    info = json.loads(plan)
    # Block comments are masked before parsing. A non-BMP character in a
    # comment can therefore have a different UTF-16 width in the original.
    extra = [i+m.start() for i,m in enumerate(re.finditer(r"[\U00010000-\U0010ffff]", masked))]
    def offset(pos):
        return pos - bisect_left(extra, pos)
    parts = []
    end = len(body)
    for start, stop in sorted(info["spans"], reverse=True):
        if not body.startswith("DialogLastCreated", offset(start)):
            raise ValueError("Shared parent reference changed")
        parts.extend([body[offset(stop):end], "uwHost50"])
        end = offset(start)
    at = offset(info["pause"])
    parts.extend([body[at:end], "uwHost50=DialogLastCreated();\n", body[:at]])
    body = "".join(reversed(parts))
    helper = galaxy("ParkedParent50").replace("@owner", info["owner"]).replace("@size",str(info["size"]))
    return body[len(prefix):-2], helper.replace("@worker",str(worker))
