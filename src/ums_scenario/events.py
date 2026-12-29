"""Adapt live editor references to the native event compiler."""
from collections import Counter
import xml.etree.ElementTree as ET

from .native import core
from .source import block, trigger_nodes

ai_workers = core.ai_workers


def _clock_inputs(root, nodes):
    calls = {node.get("Id"): node for node in root.findall("Element[@Type='FunctionCall']")}
    uses = Counter(ref.get("Id") for ref in root.iter("Event"))
    params = {node.get("Id") for node in root.findall("Element[@Type='Param']") if node.get("Id")}
    refs, facts = {}, {}
    for name, node in nodes.items():
        events = node.findall("Event")
        refs[name] = events
        facts[name] = []
        for ref in events:
            key = ref.get("Id")
            call = calls.get(key)
            native = call.find("FunctionDef[@Library='Ntve']") if call is not None else None
            args = call.findall("Parameter") if native is not None else ()
            facts[name].append((
                native.get("Id", "") if native is not None and not ref.get("Library") else "",
                uses[key] == 1, len(args), any(arg.get("Library") for arg in args),
            ))
    return calls, refs, facts, params


def _timer_event(root, event, pid, expression):
    """Keep the original parameter object for other users of the same ID."""
    first, second = event.findall("Parameter")
    event.find("FunctionDef[@Library='Ntve']").set("Id", "00000049")
    event.remove(second)
    first.set("Id", pid)
    node = ET.SubElement(root, "Element", Type="Param", Id=pid)
    ET.SubElement(node, "ParameterDef", Type="ParamDef", Library="Ntve", Id="00000086")
    ET.SubElement(node, "CustomType", Type="timer")
    ET.SubElement(node, "ScriptCode").text = block(expression)


def bind_attack_clocks(root, code, *, script_entry=None, clock_keys=None):
    """Apply a complete clock plan while keeping sibling XML references alive."""
    if "TriggerAddEventTimePeriodic" not in code and "TriggerAddEventTimeElapsed" not in code:
        return code, "", ""
    from .frontend.recovery_ast import _analysis, index
    engine = _analysis()
    if script_entry:
        facts, params = {}, set()
    else:
        nodes = trigger_nodes(engine.clock_names(code), root)
        calls, refs, facts, params = _clock_inputs(root, nodes)
    edited, runtime, report, changes, keys = engine.bind_clocks(
        code, index(code), facts, params, script_entry or None)
    for name, position, capture in changes:
        ref = refs[name][position]
        if capture is None:
            nodes[name].remove(ref)
        else:
            _timer_event(root, calls[ref.get("Id")], *capture)
    if clock_keys is not None:
        clock_keys.update(keys)
    return edited, runtime, report


def _binding_sites(text, snippet=False):
    """Expose the native coordinates for editor diagnostics."""
    from .frontend.recovery_ast import _analysis
    return [
        (start, end, (name.removeprefix("TriggerAddEvent"), args[0], tuple(args[1:])))
        for start, end, name, args in _analysis().binding_sites(text, snippet)
    ]


def bind_events(root, code):
    """Apply verified listener patches to the original ScriptCode objects."""
    from .frontend.recovery_ast import _analysis
    nodes = [node for node in root.findall("Element[@Type='FunctionCall']/ScriptCode")
             if "TriggerAddEvent" in (node.text or "")]
    if not nodes:
        return code, "", ""
    edited, runtime, report, changes = _analysis().bind_events(code, [node.text for node in nodes])
    for index, value in changes:
        nodes[index].text = value
    return edited, runtime, report
