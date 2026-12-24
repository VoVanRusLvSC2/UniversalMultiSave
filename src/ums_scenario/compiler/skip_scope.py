"""Carry the native trigger skip scope over a parked execution."""
from ..frontend.recovery_ast import _parser_input, _worker_parser
from ..templates import galaxy

FIELDS = (("bool", "uwSkip47Active", "false"), ("playergroup", "uwSkip47Group", "null"),
          ("int", "uwSkip47Count", "0"), ("trigger", "uwSkip47Callback", "null"),
          ("bool", "uwSkip47Test", "false"), ("bool", "uwSkip47Wait", "false"))


def skip_scope(actions, context):
    if "TriggerSkippableBegin" not in actions:
        return actions, ()
    if "uwSkip47" in actions or "uwSkip47" in context:
        raise ValueError("skip scope local name collision")
    prefix = "bool SkipBody(){\n"
    vm, _ = _worker_parser()
    body = vm.get("umsSkipScope")(_parser_input(prefix + actions + "\n}"),
                                  galaxy("SkipEnter").strip(), galaxy("SkipLeave").strip())
    if not body:
        raise ValueError("unresolved trigger skip scope")
    return body[len(prefix):-2], FIELDS
