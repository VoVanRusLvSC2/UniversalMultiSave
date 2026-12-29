"""Adapt Recovery call sites and editable XML nodes to the Rust observer policy."""
from ..native import core

API = core.OBSERVER_API
ACTION_IDS = dict(core.OBSERVER_GUI)
SCRIPT_ACTIONS = tuple(core.OBSERVER_TARGETS)
adapter_id = core.observer_id


def observer_sites(source, blocked=(), *, targets=SCRIPT_ACTIONS):
    from ..frontend.recovery_ast import call_sites
    wanted = set(targets).difference(blocked)

    def direct(text):
        rows = call_sites(text, wanted, exclude_local=True)
        return None if rows is None else list(map(tuple, rows))

    return core.observer_sites(source, wanted, direct)


def route_observers(source, blocked=()):
    return core.observer_route(source, observer_sites(source, blocked))


def route_xml(root):
    """Keep the original Ntve parameter definitions, including anchors and presets."""
    by_id = {v: k for k, v in ACTION_IDS.items()}
    for owner in [root, *root.findall("Library")]:
        if owner.get("Id") == API:
            continue
        for ref in owner.findall(
            "./Element[@Type='FunctionCall']/FunctionDef[@Library='Ntve']"
        ):
            name = by_id.get(ref.get("Id"))
            if name:
                ref.set("Library", API)
                ref.set("Id", adapter_id(name))


def route_libraries(root, code):
    """Route bodies by author ownership even when they precede the GUI trigger section."""
    from .call_graph import functions

    prefixes = tuple(
        "lib" + node.get("Id") + "_"
        for node in root.findall("Library")
        if node.get("Id") and node.get("Id") != API
    )
    # GUI variable initializers live before the trigger section. They can create
    # a template handle before the first callback or even the first checkpoint.
    owned = {"InitGlobals"}
    for node in root.findall("./Element[@Type='CustomScript']/ScriptCode"):
        if node.text:
            try:
                owned.update(fn.name for fn in functions(node.text))
            except ValueError:
                # A fragment can cross GUI nodes. The residual call audit still runs.
                continue

    bodies=list(functions(code))
    local={fn.name for fn in bodies if fn.name in SCRIPT_ACTIONS}

    def decorate(text):
        return route_observers(text,local)

    for lib in root.findall("Library"):
        if lib.get("Id") != API:
            for node in lib.findall("Element/ScriptCode"):
                if node.text:
                    node.text = decorate(node.text)
    patches = []
    for fn in bodies:
        if fn.name.startswith(("UMSX_", "lib"+API+"_")):
            continue
        if fn.name in owned or fn.name.startswith(prefixes):
            text = decorate(fn.body)
            if text != fn.body:
                patches.append((fn.body_start, fn.body_end, text))
    for start, end, text in reversed(patches):
        code = code[:start] + text + code[end:]
    return code


def action_report(source):
    """Count map sites before inserting control factories, adapters or replay code."""
    from .call_graph import functions
    return core.observer_report([(fn.name, fn.calls) for fn in functions(source)])


def call_audit(sources, generated):
    """Record original actions independently of calls that survive expansion."""
    from .call_graph import functions
    from .dependencies import library_helpers

    original = [(path, fn.name, fn.calls, fn.waits)
                for path, code in sources.items() for fn in functions(code)]
    remaining = [(path, fn.name, fn.calls) for path, code in generated.items()
                 if core.observer_targets(code) for fn in functions(code)]
    return core.observer_audit(original, remaining, set(library_helpers()))
