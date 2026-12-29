"""Plan the handover between old mission threads and restored handlers."""

import json
import re
import xml.etree.ElementTree as ET

from .native import core


def rewind_facts(code, point_ids=()):
    from .frontend.recovery_ast import _analysis
    return json.loads(_analysis().rewind_facts(code, list(point_ids)))


def rewind_handlers(code, adapter, lifecycle, plan=None, required=(), session_modes=None):
    """Publish a validated handover to the current map's lifecycle."""
    from .frontend.recovery_ast import _analysis
    facts = rewind_facts(code) if plan is None else plan
    request = json.dumps((facts, list(required)), separators=(",", ":"))
    patched, report, before, restore, install = _analysis().rewind_handlers(
        adapter, request, session_modes or {})
    lifecycle.before_load.extend(before)
    lifecycle.restore.extend(restore)
    lifecycle.install.extend(install)
    return patched, report


def _placed_parameters(root, pending):
    def references(children):
        return [(e.get("Type"), e.get("Id")) for e in children
                if e.get("Type") in ("FunctionCall", "Param") and e.get("Id") and not e.get("Library")]

    seeds = references(pending)
    if not seeds:
        return []
    elements, nodes = [], []
    for elem in root.iterfind("Element"):
        kind, uid = elem.get("Type"), elem.get("Id")
        if kind not in ("FunctionCall", "Param") or not uid:
            continue
        value = elem.find("ValueId")
        unit = (value.get("Id") if value is not None
                and elem.find("ValueType[@Type='unit']") is not None else None)
        elements.append(elem)
        nodes.append(((kind, uid), unit, references(elem)))
    return [(elements[i], unit, call, arg)
            for i, unit, call, arg in core.placed_parameters(nodes, seeds)]


def _apply_parameters(root, changes):
    for elem, unit_id, call, arg in changes:
        elem.remove(elem.find("ValueId"))
        elem.remove(elem.find("ValueType"))
        ET.SubElement(elem, "FunctionCall", Type="FunctionCall", Id=call)
        fn = ET.SubElement(root, "Element", Type="FunctionCall", Id=call)
        ET.SubElement(fn, "FunctionDef", Type="FunctionDef", Library="A55E0401", Id="FA2B9D19")
        ET.SubElement(fn, "Parameter", Type="Param", Id=arg)
        param = ET.SubElement(root, "Element", Type="Param", Id=arg)
        ET.SubElement(param, "ParameterDef", Type="ParamDef", Library="A55E0401", Id="B399C6E1")
        ET.SubElement(param, "ValueType", Type="int")
        ET.SubElement(param, "Value").text = unit_id
    return len(changes)


def rewrite_placed_xml(root, pending):
    return _apply_parameters(root, _placed_parameters(root, pending))


def rewrite_conditions(root, code):
    """Plan both representations before editing the live document."""
    changes = _placed_parameters(root, root.findall("Element[@Type='Trigger']/Condition"))
    if changes:
        code = core.placed_conditions(code)
    return code, _apply_parameters(root, changes)


def persistent_arrays(source, *, scalar=False, strict=False, finite=None, spans=None, models=None):
    if "libNtve_gf_CreatePingFacingAngle" not in source:
        return {}
    from .frontend.recovery_ast import _parser_input, _worker_parser
    vm, _ = _worker_parser()
    result = vm.get("umsPingArrays")(_parser_input(source), scalar, strict)
    calls, timed = core.marker_inventory(result or "[]", scalar)
    for name, duration, model in timed:
        if finite is not None:
            finite.add(name)
        if spans is not None:
            spans[name] = duration
        if models is not None:
            models[name] = model
    return dict(calls)


def marker_preflight(markers, lifecycle, clocks=None):
    """Check the selected A/B record before either world or live handles are touched."""
    checks = core.marker_preflight(list(markers), clocks or {})
    if checks and lifecycle is not None:
        lifecycle.bind(24, "UMSR_CheckMarkers")
    return checks


def objective_pings(source, lifecycle, clocks=None):
    """Join direct and campaign markers in their original storage order."""
    from .frontend.recovery_ast import _parser_input, _worker_parser, call_sites

    scalar = persistent_arrays(source, scalar=True)
    campaign = []
    checked = set()
    if "libVCMI_gf_CreateObjectivePing" in source or "PingCreate" in source:
        vm, _ = _worker_parser()
        query = vm.get("umsCampaignPings")
        text = _parser_input(source)
        campaign = list(map(tuple, json.loads(query(text) or "[]")))
        if any("[" in row[0] for row in campaign):
            checked.update(json.loads(query(text, True) or "[]"))
    arrays = persistent_arrays(source)
    markers = core.marker_merge(list(scalar.items()), campaign, list(arrays.items()))
    if not markers or ("PingDestroyAll" in source and
                       call_sites(source, {"PingDestroyAll"}, exclude_local=True) != []):
        return "", []

    finite = set()
    checked.update(persistent_arrays(source, scalar=True, strict="readback", finite=finite))
    code, keys = core.marker_workers(markers, clocks or {}, checked, finite)
    if keys and lifecycle is not None:
        lifecycle.capture.append("UMSR_SavePings();")
        lifecycle.restore.append("UMSR_LoadPings();")
    return code, keys


def worker_ping_drops(source, markers):
    """Retire the original cell without re-evaluating the cursor."""
    if not markers or "PingDestroy" not in source:
        return source
    from .frontend.recovery_ast import _parser_input, _worker_parser
    arrays = {name.split("[")[0] for name in markers if re.fullmatch(r"gv_\w+\[\d+\]", name)}
    if not arrays:
        return source
    vm, _ = _worker_parser()
    text = _parser_input(source)
    drops = vm.get("umsPingDrops")(text)
    return core.marker_release(source, text, arrays, drops) if drops else source
