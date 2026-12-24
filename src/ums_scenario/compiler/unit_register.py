"""Spill live unit registers to the normal typed continuation storage."""
import json
from functools import lru_cache

from ..frontend.recovery_ast import _parser_input, _worker_parser, _signatures


@lru_cache(maxsize=1)
def _known():
    core = json.loads(_signatures())["core"]
    return {name for name, spec in core.items() if isinstance(spec, list) and not name.startswith("lib")}


@lru_cache(maxsize=2)
def _shadow(code):
    from ..frontend.recovery_ast import index
    return {fn for _, _, fn in index(code)["functions"]} if code and "UnitLastCreated" in code else set()


def pin_unit(actions, declarations, code):
    if "UnitLastCreated" not in actions or "uwLastUnit47" in actions+declarations+code:
        return actions, declarations
    shadow = _shadow(code)
    if {"Wait", "UnitLastCreated"} & shadow:
        return actions, declarations
    prefix = "bool Probe(){\n"
    vm, _ = _worker_parser()
    plan = vm.get("umsLastUnit")(_parser_input(prefix+actions+"\n}"), json.dumps(sorted(_known()-shadow)))
    if not plan:
        return actions, declarations
    return plan[len(prefix):-2], declarations+"\nunit uwLastUnit47;\n"
