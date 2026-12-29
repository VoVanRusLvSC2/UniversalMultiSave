"""Adapt Recovery call sites and editable XML nodes to the Rust observer policy."""
from ..native import core

API = core.OBSERVER_API
ACTION_IDS = dict(core.OBSERVER_GUI)
SCRIPT_ACTIONS = tuple(core.OBSERVER_TARGETS)
adapter_id = core.observer_id


def observer_sites(source, blocked=(), *, targets=SCRIPT_ACTIONS):
    from ..frontend.recovery_ast import _analysis
    return core.observer_sites(_analysis(), source, set(targets).difference(blocked))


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
    """Update script nodes only after the complete script passed Recovery."""
    from .call_graph import current_effects
    from ..frontend.recovery_ast import _analysis

    libraries = [node for node in root.findall("Library") if node.get("Id") != API]
    nodes = [node for lib in libraries for node in lib.findall("Element/ScriptCode") if node.text]
    custom = [node.text for node in root.findall("./Element[@Type='CustomScript']/ScriptCode") if node.text]
    code, edits = core.route_libraries(
        _analysis(), current_effects(), code, [lib.get("Id", "") for lib in libraries],
        custom, [node.text for node in nodes],
    )
    for index, text in edits:
        nodes[index].text = text
    return code


def action_report(source):
    """Count map sites before inserting control factories, adapters or replay code."""
    from .call_graph import current_effects
    from ..frontend.recovery_ast import _analysis
    return core.observer_report(_analysis(), current_effects(), source)


def call_audit(sources, generated):
    """Record original actions independently of calls that survive expansion."""
    from .call_graph import current_effects
    from .dependencies import library_helpers
    from ..frontend.recovery_ast import _analysis

    return core.observer_audit(_analysis(), current_effects(), list(sources.items()),
                               list(generated.items()), set(library_helpers()))
