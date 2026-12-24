"""Retire only complete, unaliased dialog families proven by the Recovery AST."""

from ..presentation import binding_key
from ..templates import galaxy


def retirement(lines, report, private, children, include_names):
    # Includes can take an implicit alias without mentioning the global.
    if include_names.intersection({"DialogDestroy", "DialogDestroyAll", "DialogControlDestroy",
                                   "DialogControlDestroyAll", "DialogLastCreated", "DialogControlLastCreated",
                                   "EventDialogControl", "DialogControlGetDialog"}):
        return set()
    eligible = set()
    for parent, members in private.items():
        if parent in include_names or any(child not in children or child in include_names for child in members):
            continue
        key = binding_key(parent, "Dialog")
        verify, release = [], []
        for child in members:
            identity = binding_key(child, "Control")
            for part, output in (("Check", verify), ("Release", release)):
                output.append(galaxy("DialogChild" + part).strip().replace("@child", child)
                              .replace("@owner", parent).replace("@id", identity))
        lines.append(galaxy("RetireDialog").replace("@key", key).replace("@owner", parent)
                     .replace("@checks", "\n    ".join(verify)).replace("@release", "\n    ".join(release)))
        eligible.add(parent)
        report.append(f"DialogLifetime\tDialog\t{parent}\tPrivate constructor, {len(members)} children, explicit absence")
    return eligible


def observed_families(recipes, observed, report):
    """Emit the parent first, and bind children only inside this family."""
    from ..source import shape
    compiled = {}
    registered = {shape(name) for name in observed}
    for owner, (parent, body, members) in recipes.items():
        if parent or owner not in observed or not registered.issuperset(members):
            continue
        compiled[owner] = ("",body)
        for child in members:
            if child in recipes and recipes[child][0]==owner:
                body=recipes[child][1]
                if isinstance(body,dict):
                    for target,code in body.items():
                        compiled[target]=(owner,code)
                else:
                    compiled[child] = (owner,body)
    for name, (parent, _) in compiled.items():
        kind = "Control" if parent else "Dialog"
        report.append(f"ScalarWidgetFactory\t{kind}\t{name}\tGeneration-checked UI projection from an editable include.")
    return compiled


def guarded_recipe(body, identity):
    """Stop failed native constructors before replaying setters on stale handles."""
    import json
    from ..analysis.scalar_widgets import _CREATORS
    from ..frontend.recovery_ast import _parser_input, _worker_parser

    vm, _ = _worker_parser()
    from ..analysis.actions import SCRIPT_ACTIONS
    names = _CREATORS | {"UMSX_"+name for name in _CREATORS if name in SCRIPT_ACTIONS}
    guarded = vm.get("umsGuardDialogRecipe")(_parser_input(body), identity, json.dumps(sorted(names)))
    if guarded is None:
        raise ValueError(f"Recovery rejected dialog projection {identity}")
    return guarded


def expand_fixed_controls(rows, observed, compiled):
    """Specialize only written cells. Keep the compact loop for any gaps."""
    from ..source import shape
    slots={}
    for key in compiled:
        if "[" in key:
            slots.setdefault(shape(key),[]).append(int(key.rsplit("[",1)[1][:-1]))
    fallback={}
    if not slots:
        return rows,fallback
    result=[]
    for path,kind,dims in rows:
        if path not in observed or shape(path) not in slots:
            result.append((path,kind,dims))
            continue
        indices=sorted(slots[shape(path)])
        if kind!="Control" or len(dims)!=1 or not path.endswith("[i0]") or indices[-1]>=int(dims[0][1]):
            raise ValueError(f"Unresolved indexed UI binding {path}")
        for slot in indices:
            concrete=path[:-4]+f"[{slot}]"
            result.append((concrete,kind,[]))
            observed.add(concrete)
        if len(indices)<int(dims[0][1]):
            result.append((path,kind,dims))
            fallback[path]=" && ".join(f"i0!={slot}" for slot in indices)
    return result,fallback


def startup_controls(candidates, persistent, fixed, children, private, includes):
    """Intersect the private control proof with the final startup binding inventory."""
    from collections import Counter
    counts = Counter(record[0] for record in persistent.values())
    startup = {callback for trigger, callback in fixed.items()
               if counts[callback] == 1 and persistent[trigger][1] == ["TriggerAddEventMapInit"]
               and trigger not in includes and callback not in includes}
    return {key:(kind,writes) for key, (callback, trigger, kind, writes) in candidates.items()
            if callback in startup and fixed.get(trigger)==callback
            and key in children and children[key][0] in private}
