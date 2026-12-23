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
                compiled[child] = (owner,recipes[child][1])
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
