"""Persist the pose and inputs of an isolated timed panel per wait."""
import json

from ..frontend.recovery_ast import _worker_parser


def motion_plan(actions, declarations, code):
    if not all(name in actions for name in ("DialogCreate(", "CreateDialogItem",
                                            "UMSL47_DialogDestroy(DialogLastCreated())", "Wait(")):
        return None
    if "uwMotion48" in actions+declarations or "int UMSL47_DialogCreate(" not in code:
        return None
    vm, _ = _worker_parser()
    plan = vm.get("umsMotionPanel")("bool Test(){\n"+declarations+"\n"+actions+"\n}")
    return json.loads(plan) if plan else None
