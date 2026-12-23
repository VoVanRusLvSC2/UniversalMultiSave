"""Handle invalid initial IDs without evaluating array indexes twice."""
from ..frontend.recovery_ast import index
from ..templates import galaxy


def guard_retained(source, kind, expected, local_expected=0, cutscenes=0, libraries=()):
    tree = index(source)
    if tree["errors"]:
        raise ValueError(f"Cannot verify retained {kind} lifetime: {tree['errors'][0]}")
    edits = []
    locals_seen=0
    scenes_seen=0
    scene_sites={(start,end) for start,end,_,name,n in tree["calls"]
                 if name=="CutsceneGetTriggerControl" and n==1}
    native = kind + "Destroy"
    excluded=[(start,end) for start,end,fn in tree["functions"]
              if any(fn.startswith("lib"+name+"_") for name in libraries)]
    for start, end, _, name, argc in tree["calls"]:
        if name != native or argc != 1:
            continue
        if any(lo<=start<hi for lo,hi in excluded):
            continue
        expression = source[start:end].strip()
        argument = expression[expression.index("(")+1:-1].strip()
        if argument.startswith(("lp_","lv_")):
            locals_seen+=1
            continue
        if kind=="DialogControl" and (start+expression.index(argument),start+expression.index(argument)+len(argument)) in scene_sites:
            scenes_seen+=1
        elif not argument.startswith(("gv_", "EventDialogControl(", "DialogControlLastCreated(", "DialogLastCreated(")):
            continue
        edits.append((start, start+len(native)))
    if len(edits) != expected or locals_seen!=local_expected or scenes_seen!=cutscenes:
        raise ValueError(f"Unexpected {kind} destroy sites in Recovery AST")
    if not edits:
        return source
    for start, end in sorted(edits, reverse=True):
        source = source[:start] + "UMSL47_Hide" + kind + source[end:]
    first = min(left for left, _ in edits)
    owner = next((pos for pos, end, _ in tree["functions"] if pos < first < end), None)
    if owner is None:
        raise ValueError(f"Unowned {kind} lifetime change")
    # Worker extraction can move the first call above its original owner.
    # Place bindings before the earliest trigger definition, which is the
    # compiler's insertion point for all generated continuations.
    first_trigger = min((pos for pos, _, name in tree["functions"]
                         if name.startswith("gt_") and name.endswith("_Func")), default=owner)
    at = source.rfind("\n", 0, min(owner,first_trigger)) + 1
    return source[:at] + galaxy("Retain" + kind) + "\n" + source[at:]
