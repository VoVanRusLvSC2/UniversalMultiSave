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


def motion_locals(plan, locals_, data):
    # The current pose and the loop's next counters are deliberately distinct.
    locals_.extend(["int uwMotion48Panel;", "int uwMotion48Image;", "int uwMotion48Generation;"])
    data.append(("motion", "uwMotion48Panel"))
    data.append(("motionepoch", "uwMotion48Generation"))
    for name in plan["pose"]:
        locals_.append(f"int {name};")
        data.append(("int", name))
    for name, kind in plan["inputs"]:
        if (kind, name) not in data:
            data.append((kind, name))
