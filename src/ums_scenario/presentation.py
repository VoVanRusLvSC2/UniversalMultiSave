"""Apply a validated Galaxy and GUI edit plan to the host's live editor nodes."""
import xml.etree.ElementTree as ET

from .analysis.actions import SCRIPT_ACTIONS
from .frontend.recovery_ast import _analysis
from .keys import binding_key
from .native import core
from .rewind import placed_groups, _apply_parameters
from .source import block, editor_snapshot

OBSERVERS = frozenset(SCRIPT_ACTIONS)
unit_animations = core.unit_animations
index_table_names = core.index_table_names
placed_actions = core.placed_actions


def presentation_token(fn, args):
    return core.presentation_token(_analysis(), fn, args)


def _placed_ids(doodads):
    return [n for n in doodads if type(n) is int and 0 < n <= 2147483647]


def observe_actions(body, recipes, counts, actors, vision=False, doodads=()):
    transformed, commands, handles, observations = core.observe_actions(
        _analysis(), body, bool(vision), _placed_ids(doodads)
    )
    recipes.update(commands)
    actors.update(handles)
    for name in observations:
        counts[name] = counts.get(name, 0) + 1
    return transformed


def _script(action, text):
    for child in list(action):
        action.remove(child)
    ET.SubElement(action, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
    ET.SubElement(action, "ScriptCode").text = block(text)


def _used(root):
    return {entry.get("Id", "") for entry in root.findall("Element")}


def gate_events(root, code, library=""):
    """Match all library scopes before modifying any handler."""
    scopes = [(root, library)]
    if not library:
        scopes.extend(
            (lib, lib.get("Id")) for lib in root.findall("Library")
            if lib.get("Id") not in (None, "", core.OBSERVER_API) and lib.find("Root") is not None
        )
    owners, inputs = [], []
    for tree, ident in scopes:
        nodes, projection = editor_snapshot(tree)
        owners.append(nodes)
        active = {i for i, node in enumerate(nodes) if node.find("Action") is not None}
        inputs.append((ident, projection, active, _used(tree)))
    code, check, pending = core.gate_events(code, inputs)
    for scope, index, uid in pending:
        tree, ident = scopes[scope]
        node = owners[scope][index]
        owner = {"Library": ident} if ident else {}
        ref = ET.Element("Action", Type="FunctionCall", Id=uid, **owner)
        node.insert(list(node).index(node.find("Action")), ref)
        _script(ET.SubElement(tree, "Element", Type="FunctionCall", Id=uid), check)
    return code, len(pending)


def visual_bindings(root, code, runtime, cinema, vision=False, doodads=()):
    """Keep unknown attributes, GUI metadata and element identity on retained calls."""
    nodes, tree = editor_snapshot(root)
    actions = {i: [(a.get("Type", ""), a.get("Id", "")) for a in n.findall("Action")]
               for i, n in enumerate(nodes) if n.get("Type") == "Trigger"}
    calls = root.findall("Element[@Type='FunctionCall']")
    call_rows = [
        (node.get("Id", ""), [f.get("Id", "") for f in node.findall("FunctionDef[@Library='Ntve']")],
         {p.get("Id", "") for p in node.findall("Parameter")})
        for node in calls
    ]
    doc = (tree, _used(root), actions, call_rows, [a.get("Id", "") for a in root.findall("Element/Action")])
    settings = bool(cinema), bool(vision), _placed_ids(doodads)
    code, runtime, repaint, report, changes = core.visual_bindings(
        _analysis(), doc, code, runtime, settings
    )
    groups = [nodes[i].findall("Action") if placed else [] for i, placed, _, _ in changes]
    reserved = {addition[1] for _, _, _, addition in changes if addition}
    parameters = placed_groups(root, groups, reserved)
    for (index, _, leaves, addition), params in zip(changes, parameters, strict=True):
        _apply_parameters(root, params)
        for call, text in leaves:
            _script(calls[call], text)
        if not addition:
            continue
        replace, uid, text = addition
        node = nodes[index]
        if replace:
            for action in node.findall("Action"):
                node.remove(action)
        ET.SubElement(node, "Action", Type="FunctionCall", Id=uid)
        _script(ET.SubElement(root, "Element", Type="FunctionCall", Id=uid), text)
    return code, runtime, repaint, report


def observed_adapter(source):
    return core.observed_calls(_analysis(), source, True)


def observed_calls(source):
    return core.observed_calls(_analysis(), source, False)
