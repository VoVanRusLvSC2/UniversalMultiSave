"""Plan the handover between old mission threads and restored handlers."""

import hashlib
import json
import re
import xml.etree.ElementTree as ET

from .source import clean
from .native import core


def rewind_facts(code, point_ids=()):
    from .frontend.recovery_ast import _constant_events, _parser_input, _worker_parser, _vm
    # Large generated scripts can exceed the shared query heap. Keep their AST
    # isolated so neither its nodes nor its higher limit persist into another map.
    if len(code) >= 4 * 1024 * 1024:
        vm = _vm(full=True)
        vm.set_memory_limit(768 * 1024 * 1024)
    else:
        vm, _ = _worker_parser()
    facts=vm.get("umsRewindFacts")
    return json.loads(facts(_parser_input(code), _constant_events(), None, None, json.dumps(sorted(point_ids))))


def rewind_handlers(code, adapter, lifecycle, plan=None, required=(), session_modes=None):
    """Stop only map-owned instances after backup. Reconnect placed-unit listeners on replacement."""
    from .frontend.recovery_ast import _parser_input, _worker_parser, _vm
    _, destroyed, placed, listeners = plan if plan is not None else rewind_facts(code)
    if len(adapter) >= 4 * 1024 * 1024:
        vm = _vm(full=True)
        vm.set_memory_limit(768 * 1024 * 1024)
    else:
        vm, _ = _worker_parser()
    registered, _, _, _=json.loads(vm.get("umsRewindFacts")(_parser_input(adapter)))
    hooks = []
    install = []
    report = []
    targets = sorted(t for t in set(registered).difference(destroyed)
                     if not t.lower().startswith("gt_ums"))
    if targets:
        hooks += [
            "// Called only after approval and emergency capture. Saving never kills live work.",
            "void UMSR_Stop() {",
        ]
        for target in targets:
            mode = (session_modes or {}).get(target)
            guard = mode + " && " if mode else ""
            hooks.append(
                f"    if ({guard}{target}!=null && TriggerActiveCount({target})>0) {{ TriggerStop({target}); }}"
            )
        hooks += ["}"]
        lifecycle.before_load.append("UMSR_Stop();")
        report.append(f"StopOnLoad\t{len(targets)}\tMap-owned handlers after emergency capture")
    ids = sorted(placed, key=int)
    for i in range(0, len(ids), 40):
        install.append('    UMS_BindBatch("' + " ".join(ids[i : i + 40]) + '");')
    if ids:
        report.append(f"PlacedUnits\t{len(ids)}\tStable editor IDs")
    events = dict.fromkeys(map(tuple, listeners))
    for kind, target, uid, tail, center in required:
        if target not in targets or uid not in ids or (kind,target,uid,tail,center) not in events:
            raise ValueError(f"Missing generated subscription {target} {kind} on placed unit {uid}")
    rebind = []
    for kind, target, uid, tail, center in events:
        if target not in targets:
            continue
        argument = "null,u" if center else "UnitRefFromUnit(u)"
        name = "umsrLast" + str(len(rebind) // 5)
        hooks.append(f"unit {name};")
        install.append(f"    {name}=UnitFromId({uid});")
        rebind += [
            f"    u=UMS_Placed({uid});",
            f"    if (u!=null && u!={name} && {target}!=null) {{",
            f"        TriggerAddEvent{kind}({target},{argument}{tail});",
            f"        {name}=u;",
            "    }",
        ]
    post = []
    if rebind:
        hooks += (
            [
                "// Keep the initial event binding when a placed object survived the rewind.",
                "void UMSR_Rebind() {",
                "    unit u;",
            ]
            + rebind
            + ["}"]
        )
        post.append("UMSR_Rebind();")
        report.append(f"PlacedEvents\t{len(rebind) // 5}\tPlaced unit listeners with fixed filters")
    if "void UMSR_Stage()" in adapter:
        post.append("UMSR_Stage();")
    lifecycle.restore.extend(post)
    lifecycle.install.extend(install)
    return "\n".join(hooks) + "\n" + adapter, "".join(line + "\n" for line in report)


def rewrite_placed_xml(root, pending):
    """Replace literal unit parameters only under the supplied GUI references."""
    elements = {(e.get("Type"), e.get("Id")): e for e in root.findall("Element")}
    pending = list(pending)
    visited = set()
    changed = 0
    while pending:
        ref = pending.pop()
        key = ref.get("Type"), ref.get("Id")
        if ref.get("Library") or key in visited or key not in elements:
            continue
        visited.add(key)
        elem = elements[key]
        if key[0] not in ("FunctionCall", "Param"):
            continue
        pending.extend(elem)
        literal = elem.find("ValueId")
        if (
            key[0] != "Param"
            or elem.find("ValueType[@Type='unit']") is None
            or literal is None
            or not literal.get("Id", "").isdigit()
        ):
            continue
        unit_id = literal.get("Id")
        call = hashlib.sha256(("call" + key[1]).encode()).hexdigest()[:8].upper()
        arg = hashlib.sha256(("arg" + key[1]).encode()).hexdigest()[:8].upper()
        if ("FunctionCall", call) in elements or ("Param", arg) in elements:
            raise ValueError("Placed unit expression ID already exists")
        elem.remove(literal)
        elem.remove(elem.find("ValueType"))
        ET.SubElement(elem, "FunctionCall", Type="FunctionCall", Id=call)
        fn = ET.SubElement(root, "Element", Type="FunctionCall", Id=call)
        ET.SubElement(fn, "FunctionDef", Type="FunctionDef", Library="A55E0401", Id="FA2B9D19")
        ET.SubElement(fn, "Parameter", Type="Param", Id=arg)
        param = ET.SubElement(root, "Element", Type="Param", Id=arg)
        ET.SubElement(param, "ParameterDef", Type="ParamDef", Library="A55E0401", Id="B399C6E1")
        ET.SubElement(param, "ValueType", Type="int")
        ET.SubElement(param, "Value").text = unit_id
        changed += 1
    return changed


def rewrite_conditions(root, code):
    """Update condition expressions without changing original event registrations."""
    changed = rewrite_placed_xml(root, root.findall("Element[@Type='Trigger']/Condition"))
    if changed:
        # Worker bodies are already rewritten. Only native condition sections remain.
        def replace_condition(m):
            part = m[0]
            spans = list(re.finditer(r"\bUnitFromId(?=\(\d+\))", clean(part)))
            for match in reversed(spans):
                part = part[: match.start()] + "UMS_Placed" + part[match.end() :]
            return part

        code = re.sub(
            r"(?ms)^bool gt_\w+_Func\s*\([^;\n]*\)\s*\{(?:(?!^\}).)*?// Actions",
            replace_condition,
            code,
        )
    return code, changed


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
