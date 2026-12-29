"""Rebind a delayed fade to the NativeLib screen slot on resume only."""
from string import Template

from ..frontend.recovery_ast import _analysis
from .pending_ui import scope
from ..native import core

DISPLAY = "libNtve_gf_DisplayScreenButton"


class SlotTemplate(Template):
    delimiter = "@"


def bind(actions, code, plans=None, owner=None):
    text, bound, site = scope(code).screen_button(_analysis(), actions, plans is not None and bool(owner))
    if site:
        plans[owner] = site
    return text, bound


eligible_include = core.independent_screen
