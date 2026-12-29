"""Rebind a delayed fade to the NativeLib screen slot on resume only."""
from string import Template

from ..frontend.recovery_ast import _analysis
from .pending_ui import scope
from ..templates import galaxy

DISPLAY = "libNtve_gf_DisplayScreenButton"


class SlotTemplate(Template):
    delimiter = "@"


def bind(actions, code, plans=None, owner=None):
    text, bound, site = scope(code).screen_button(_analysis(), actions, plans is not None and bool(owner))
    if site:
        plans[owner] = site
    return text, bound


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
