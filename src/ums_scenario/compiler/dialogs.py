"""Retire only complete, unaliased dialog families proven by the Recovery AST."""

from ..native import core
from ..templates import galaxy


def retirement(lines, report, private, children, include_names, *, cell_keys=None, indexed=False):
    owners, code, notes = core.retire_dialogs(
        private, set(children), set(include_names), cell_keys or {}, indexed
    )
    lines.extend(code)
    report.extend(notes)
    return owners


def guarded_recipe(body, identity, release_pair=False):
    """Stop failed native constructors before replaying setters on stale handles."""
    import json
    from ..analysis.scalar_widgets import _CREATORS
    from ..frontend.recovery_ast import _parser_input, _worker_parser

    vm, _ = _worker_parser()
    from ..analysis.actions import SCRIPT_ACTIONS
    names = _CREATORS | {"UMSX_"+name for name in _CREATORS if name in SCRIPT_ACTIONS}
    guarded = vm.get("umsGuardDialogRecipe")(_parser_input(body), identity, json.dumps(sorted(names)), release_pair)
    if guarded is None:
        raise ValueError(f"Recovery rejected dialog projection {identity}")
    return guarded


def label_resets(lines, staged, panels):
    """Emit after child constructors and before the ordinary per-seat pass."""
    owners, code = core.reset_labels(staged, panels)
    lines.extend(code)
    return owners


def retains_dialog(code, tree):
    """Match the single actual function body, not a quoted template or comment."""
    spans = [(start, end) for start, end, name in tree["functions"] if name == "UMSL47_HideDialog"]
    return core.retains_dialog(code, spans)


def inventory(code, include_names=(), scroll=None, *, copies=False):
    """Run Recovery once and return the normalized dialog inventory."""
    import json
    from types import SimpleNamespace
    from ..frontend.recovery_ast import _parser_input, _worker_parser, index

    if "DialogCreate" not in code:
        return SimpleNamespace(**json.loads(core.dialog_projection("{}", set(), False, False)))
    vm, _ = _worker_parser()
    from ..analysis.scalar_widgets import map_record_handles
    scalars = []
    fields = map_record_handles(code, include_names, scalars)
    prefixes = {}
    if "DialogControlAddItem" in code:
        from ..analysis.list_plan import list_prefixes
        prefixes = list_prefixes(index(code), {*scalars, *fields}, include_names)
    raw = vm.get("umsDialogBuilders")(
        _parser_input(code), True, json.dumps(fields), False, json.dumps(scalars),
        False, copies, "[]", json.dumps(sorted(include_names)), json.dumps(prefixes),
        json.dumps(scroll or {}),
    )
    hidden = galaxy("RetainDialog").strip() in code and retains_dialog(code, index(code))
    normalized = core.dialog_projection(raw, set(include_names), hidden, bool(scroll))
    return SimpleNamespace(**json.loads(normalized))


def project_families(code, *, include_names=(), scroll=None, **outputs):
    """Compatibility adapter for focused Recovery probes."""
    data = inventory(code, include_names, scroll, copies=outputs.get("copies") is not None)
    for name, target in outputs.items():
        if target is not None:
            rows = getattr(data, name)
            if isinstance(target, list):
                target.extend(rows)
            else:
                target.update(rows)
    return data.dialogs, data.children, data.private


bind_presets = core.dialog_presets


def inherited_labels(scripts, scalar, checks, report):
    labels, guards, notes = core.inherited_labels(scripts.inherited_labels, scalar)
    checks.extend(guards)
    report.extend(notes)
    return labels


def emit_constructors(lines, report, children, builders, eligible, paired):
    core.dialog_constructors(lines, report, children, builders, eligible, paired, guarded_recipe)


def dialog_templates(code):
    return dialog_projection(code)[0]


def dialog_projection(code):
    return project_families(code)[:2]


def field_names(scripts, code):
    labels = core.field_labels(scripts.roots, code)
    return set(labels), labels
