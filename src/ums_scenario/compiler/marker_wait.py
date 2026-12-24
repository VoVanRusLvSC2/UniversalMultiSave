"""Bind delayed native marker updates to the restored map handle."""
import json
from bisect import bisect_left

from ..frontend.recovery_ast import _parser_input, _worker_parser
from ..templates import galaxy


def marker_resume(actions, markers):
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
    extra=[]
    for i,c in enumerate(text):
        if ord(c)>65535:
            extra.append(i+len(extra)+1)
    capture,start,end,left,right=(i-bisect_left(extra,i)-len(prefix) for i in offsets)
    if not actions.startswith("PingSetPosition",start) or not actions.startswith("PingLastCreated",left):
        return actions, False
    tail=end
    while tail<len(actions) and actions[tail].isspace():
        tail+=1
    if actions[tail:tail+1]!=";":
        return actions, False
    branch=(galaxy("MarkerResume").replace("@field",name)
            .replace("@restored",actions[start:left]+name+actions[right:end])
            .replace("@original",actions[start:end]))
    # A worker may have resumed at an earlier wait, before the constructor.
    # In that case the native register belongs to this execution again.
    if actions[capture-1:capture]!=";":
        return actions, False
    reset=galaxy("MarkerCapture")
    return actions[:capture]+reset+actions[capture:start]+branch+actions[tail+1:], True
