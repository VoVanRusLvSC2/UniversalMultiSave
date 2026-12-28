"""Rebind a delayed fade to the NativeLib screen slot on resume only."""
import json
from string import Template

from ..frontend.recovery_ast import _constant_events, _parser_input, _worker_parser, index
from ..templates import galaxy

DISPLAY = "libNtve_gf_DisplayScreenButton"


class SlotTemplate(Template):
    delimiter = "@"


def bind(actions, code, plans=None, owner=None):
    if DISPLAY not in actions or "DialogControlLastCreated" not in actions or "uwScreenResume" in code:
        return actions,False
    prefix = "void Body(){\n"
    text = _parser_input(prefix+actions+"\n}")
    vm,_ = _worker_parser()
    plan = vm.get("umsScreenWait")(text)
    if not plan:
        return actions,False
    slot,callback,constants,*rest = json.loads(plan)
    capture,start,end,create,initial,fade,original,first,stop = rest
    tree = index(code)
    globals_ = {n:(kind,dims) for n,kind,dims,_ in tree["state"]["globals"]}
    immutable = json.loads(_constant_events())["constants"]
    if (tree["errors"] or globals_.get(callback)!=("trigger",[]) or
            any(immutable.get(n)!="int" or n in globals_ for n in constants) or
            any(fn in (DISPLAY,"StringExternal","DialogControlLastCreated","PlayerGroupAll",
                       "DialogControlFadeTransparency","libNtve_gf_ScreenButton",
                       "libNtve_gf_SetScreenButtonBorderImage","libNtve_gf_ScreenButtonDialog",
                       "libNtve_gf_HideScreenButton") for _,_,fn in tree["functions"])):
        return actions,False
    calls = [fn for _,_,_,fn,_ in tree["calls"]]
    if calls.count(DISPLAY)!=1 or "DialogDestroyAll" in calls:
        return actions,False
    # Recovery offsets count UTF-16 code units, including astral characters in comments.
    encoded = text.encode("utf-16-le")
    capture,start,end,first,stop = (len(encoded[:2*n].decode("utf-16-le"))-len(prefix)
                                     for n in (capture,start,end,first,stop))
    if actions[capture-1:capture]!=";" or actions[start:end]!=original:
        return actions,False
    branch = SlotTemplate(galaxy("ScreenResume50")).substitute(
        slot=slot,create=create,initial=initial,fade=fade,original=original)
    if (plans is not None and owner and independent(code, callback, calls, slot)
            and calls.count("libNtve_gf_SetScreenButtonBorderImage")==len(constants)-1):
        plans[owner] = (slot,callback,create)
        capture_code = SlotTemplate(galaxy("ScreenPublish50")).substitute(
            slot=slot, initial=initial, original=actions[first:stop])
        return actions[:first]+capture_code+actions[stop:start]+branch+actions[end:],True
    return actions[:capture]+galaxy("ScreenCapture50")+actions[capture:start]+branch+actions[end:],True


def independent(code, callback, calls, slot):
    """Only take ownership of an exclusive static slot with a startup trigger."""
    from ..frontend.recovery_ast import permanent_triggers
    if ("uwScreenPublished50" in code or "UMSW_Screen50" in code or "libNtve_gv_screenButton" in code or
            any(name in calls for name in ("libNtve_gf_ScreenButtonDialog","DialogControlDestroyAll",
                                            "libNtve_gf_HideScreenButton","libNtve_gf_FlashScreenButton",
                                            "libNtve_gf_StopFlashingScreenButton")) or
            calls.count("libNtve_gf_SetScreenButtonBorderImage")>1):
        return False
    vm,_ = _worker_parser()
    return (vm.get("umsScreenAccess")(_parser_input(code),slot) and
            callback in permanent_triggers(code, screen_callbacks=(callback,)))



def eligible_include(includes, actions):
    return DISPLAY in actions and not any(symbol in includes for symbol in (
        "ScreenButton", "libNtve_gv_screenButton", "DialogDestroyAll", "DialogControlDestroyAll",
        "uwScreenPublished50", "UMSW_Screen50"))


def finalize(plans, workers, callbacks, report):
    active = [(owner,plan) for owner,plan in plans.items() if owner in workers
              and "uwScreenPublished50=" in workers[owner][1]]
    if not active:
        return None
    if len(active)!=1:
        raise ValueError("Ambiguous shared screen slot")
    owner,(slot,callback,create) = active[0]
    callbacks.add(callback)
    report.append(f"ScreenSlot50\t{owner}\t{slot}\t{callback}")
    return SlotTemplate(galaxy("ScreenSlot50")).substitute(slot=slot,callback=callback,create=create)


def attach(safety, io):
    """Preflight runs before mutation, and restore precedes worker launch."""
    for template, marker in ((safety,"    @joinPrepare"), (io,"    @joinNumber"), (io,"    @joinClear")):
        if template.count(marker)!=1:
            raise ValueError("Missing or repeated screen checkpoint hook")
    check,save,load = galaxy("ScreenHooks50").splitlines()
    safety = safety.replace("    @joinPrepare","    "+check+"\n    @joinPrepare")
    io = io.replace("    @joinNumber","    "+save+"\n    @joinNumber")
    io = io.replace("    @joinClear","    "+load+"\n    @joinClear")
    return safety, io
