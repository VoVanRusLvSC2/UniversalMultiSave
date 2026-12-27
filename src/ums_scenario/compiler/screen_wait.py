"""Rebind a delayed fade to the NativeLib screen slot on resume only."""
import json
from string import Template

from ..frontend.recovery_ast import _constant_events, _parser_input, _worker_parser, index
from ..templates import galaxy

DISPLAY = "libNtve_gf_DisplayScreenButton"


class SlotTemplate(Template):
    delimiter = "@"


def bind(actions, code):
    if DISPLAY not in actions or "DialogControlLastCreated" not in actions or "uwScreenResume" in code:
        return actions,False
    prefix = "void Body(){\n"
    text = _parser_input(prefix+actions+"\n}")
    vm,_ = _worker_parser()
    plan = vm.get("umsScreenWait")(text)
    if not plan:
        return actions,False
    slot,callback,constants,*rest = json.loads(plan)
    capture,start,end,create,initial,fade,original = rest
    tree = index(code)
    globals_ = {n:(kind,dims) for n,kind,dims,_ in tree["state"]["globals"]}
    immutable = json.loads(_constant_events())["constants"]
    if (tree["errors"] or globals_.get(callback)!=("trigger",[]) or
            any(immutable.get(n)!="int" or n in globals_ for n in constants) or
            any(fn in (DISPLAY,"StringExternal","DialogControlLastCreated","PlayerGroupAll",
                       "DialogControlFadeTransparency","libNtve_gf_ScreenButton",
                       "libNtve_gf_SetScreenButtonBorderImage") for _,_,fn in tree["functions"])):
        return actions,False
    calls = [fn for _,_,_,fn,_ in tree["calls"]]
    if calls.count(DISPLAY)!=1 or "DialogDestroyAll" in calls:
        return actions,False
    # Recovery offsets count UTF-16 code units, including astral characters in comments.
    encoded = text.encode("utf-16-le")
    capture,start,end = (len(encoded[:2*n].decode("utf-16-le"))-len(prefix) for n in (capture,start,end))
    if actions[capture-1:capture]!=";" or actions[start:end]!=original:
        return actions,False
    branch = SlotTemplate(galaxy("ScreenResume50")).substitute(
        slot=slot,create=create,initial=initial,fade=fade,original=original)
    return actions[:capture]+galaxy("ScreenCapture50")+actions[capture:start]+branch+actions[end:],True
