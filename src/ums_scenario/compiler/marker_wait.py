"""Bind delayed native marker updates to the restored map handle."""
import json
from ..native import core

from ..frontend.recovery_ast import _parser_input, _worker_parser


def marker_resume(actions, markers, timed=()):
    if not markers or "PingSetPosition" not in actions or "PingLastCreated" not in actions:
        return actions, False
    if "uwMarkerResume" in actions:
        return actions, False
    prefix="void MarkerBody(){\n"
    text=_parser_input(prefix+actions+"\n}")
    vm,_=_worker_parser()
    plan=vm.get("umsDelayedMarker")(text,json.dumps(sorted(markers)))
    if not plan:
        return actions, False
    name,*offsets=json.loads(plan)
    updated = core.marker_resume(actions, text, len(prefix), name, offsets, name in timed)
    return (updated, True) if updated is not None else (actions, False)
