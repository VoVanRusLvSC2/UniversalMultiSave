"""Plan the handover between old mission threads and restored handlers."""

import hashlib
import json
import re
import xml.etree.ElementTree as ET

from .source import clean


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


def rewind_handlers(code, adapter, lifecycle, plan=None, required=()):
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
            hooks.append(
                f"    if ({target}!=null && TriggerActiveCount({target})>0) {{ TriggerStop({target}); }}"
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


def _angle_marker(line):
    """Use saved geometry, never evaluate the original target expression on load."""
    from .frontend.calls import calls

    if not line.startswith("libNtve_gf_CreatePingFacingAngle("):
        return None
    try:
        factory = next(calls(line))
    except (ValueError, StopIteration):
        return None
    if len(factory.args) != 6 or line[factory.end:].strip() != ";":
        return None
    players, model, _, _, duration, _ = factory.args
    # Short-lived markers can expire without PingDestroy. Only support the
    # permanent and maximum-duration forms when the constructor is unambiguous.
    if (players != "PlayerGroupAll()" or not re.fullmatch(r'"\w+"', model)
            or not re.fullmatch(r"(?:0|524287)(?:\.0+)?", duration)):
        return None
    return model, duration


def persistent_arrays(source, *, scalar=False):
    if "libNtve_gf_CreatePingFacingAngle" not in source:
        return {}
    import json
    from .frontend.recovery_ast import _parser_input, _worker_parser
    vm,_=_worker_parser()
    result=vm.get("umsPingArrays")(_parser_input(source),scalar)
    recipes={}
    for name,(model,duration) in json.loads(result or "[]"):
        if scalar:
            key="Marker"+hashlib.sha256(name.encode()).hexdigest()[:16]
            recipes[name]=(f'PingCreate(PlayerGroupAll(),{model},UMS_LoadPoint("{key}"),'
                           f'UMS_LoadColor("{key}"),{duration});')
            continue
        dims=re.findall(r"\bint\[(\d+)\]\s+"+name+r"\s*;",clean(source))
        if len(dims)!=1 or not 1<=int(dims[0])<=64:
            continue
        for i in range(int(dims[0])):
            field=f"{name}[{i}]"
            key="Marker"+hashlib.sha256(field.encode()).hexdigest()[:16]
            recipes[field]=(f'PingCreate(PlayerGroupAll(),{model},UMS_LoadPoint("{key}"),'
                            f'UMS_LoadColor("{key}"),{duration});')
    return recipes


def marker_preflight(markers, lifecycle):
    """Check the selected A/B record before either world or live handles are touched."""
    if not markers:
        return ""
    from .templates import galaxy
    checks=[]
    for field in markers:
        key="Marker"+hashlib.sha256(field.encode()).hexdigest()[:16]
        checks.append(f'    if (!UMSR_MarkerRecord("{key}")) {{ DataTableSetString(true,"UMS.Block","Invalid marker {key}"); return false; }}')
    lifecycle.bind(24,"UMSR_CheckMarkers")
    return galaxy("PingPreflight").replace("@checks","\n".join(checks))


def objective_pings(source, lifecycle):
    """Recreate only persistent markers with an unambiguous factory and a named destination."""
    lines = source.splitlines()
    markers = persistent_arrays(source,scalar=True)
    declared = set(re.findall(r"\bint\s+(\w+)\b",clean(source))) if "libNtve_gf_CreatePingFacingAngle" in source else set()
    for i, line in enumerate(lines[:-1]):
        call = line.strip()
        angle = _angle_marker(call)
        if not angle:
            continue
        match = re.fullmatch(
            r"\s*(gv_\w+(?:\.\w+|\[\d+\])*)\s*=\s*PingLastCreated\(\);\s*", lines[i + 1]
        )
        if not match:
            continue
        field = match[1]
        if field in declared:
            continue
        if field in markers:
            markers[field] = None
            continue
        key = "Marker" + hashlib.sha256(field.encode()).hexdigest()[:16]
        model, duration = angle
        markers[field] = (f'PingCreate(PlayerGroupAll(),{model},UMS_LoadPoint("{key}"),'
                          f'UMS_LoadColor("{key}"),{duration});')
    if "libVCMI_gf_CreateObjectivePing" in source or "PingCreate" in source:
        import json
        from .frontend.recovery_ast import _parser_input, _worker_parser
        vm,_=_worker_parser()
        pairs=vm.get("umsCampaignPings")(_parser_input(source))
        for field, model in json.loads(pairs or "[]"):
            key="Marker"+hashlib.sha256(field.encode()).hexdigest()[:16]
            # VoidCampaignMissionLib also activates a sound trigger. Recreate
            # just the persistent shell. UMS_PingState replays scale and tooltip.
            markers.setdefault(field,(f'PingCreate(PlayerGroupAll(),{model},UMS_LoadPoint("{key}"),'
                                      f'UMS_LoadColor("{key}"),0.0);'))
    markers.update(persistent_arrays(source))
    if "PingDestroyAll(" in clean(source):
        return "", []
    save = []
    load = []
    keys = []
    from .templates import galaxy
    template = galaxy("PingRestore")
    for field, call in markers.items():
        if not call:
            continue
        key = "Marker" + hashlib.sha256(field.encode()).hexdigest()[:16]
        # Never borrow LastCreated when native creation fails.
        save.append(f'    UMS_SaveBool("{key}Live",{field}>0);')
        save.append(f'    if ({field}>0) {{ UMS_SaveBool("{key}Attached",PingGetUnit({field})!=null); UMS_PingState("{key}",{field},true); }}')
        load.append(template.replace("@field", field).replace("@key", key).replace("@create", call).rstrip())
        keys.append(field)
    if not keys:
        return "", []
    lifecycle.capture.append("UMSR_SavePings();")
    lifecycle.restore.append("UMSR_LoadPings();")
    return "\n".join(
        [
            "// Store presence independently of the temporary ping ID.",
            "void UMSR_SavePings() {",
            *save,
            "}",
            "// Remove future markers and restore missing objective pointers.",
            "void UMSR_LoadPings() {",
            "    int umsrPrevious;",
            "    unit umsrTarget;",
            *load,
            "}",
            "",
        ]
    ), keys


def worker_ping_drops(source, markers):
    """Retire a marker in its original array slot without evaluating its cursor twice."""
    if not markers or "PingDestroy" not in source:
        return source
    from bisect import bisect_left
    import json
    from .frontend.recovery_ast import _parser_input, _worker_parser
    from .templates import galaxy
    arrays={name.split("[")[0] for name in markers if re.fullmatch(r"gv_\w+\[\d+\]",name)}
    if not arrays:
        return source
    vm,_=_worker_parser()
    drops=vm.get("umsPingDrops")(_parser_input(source))
    if not drops:
        return source
    extra=[]
    for i,c in enumerate(_parser_input(source)):
        if ord(c)>65535:
            extra.append(i+len(extra)+1)
    used=set()
    for start,end,array,left,right in sorted(json.loads(drops),reverse=True):
        if array not in arrays:
            continue
        start,end,left,right=(i-bisect_left(extra,i) for i in (start,end,left,right))
        if not source.startswith("PingDestroy",start) or source[end-1]!=")":
            raise ValueError("Invalid marker release range")
        source=source[:start]+f"UMSR47_Drop_{array}("+source[left:right]+")"+source[end:]
        used.add(array)
    return "".join(galaxy("PingDrop").replace("@array",a) for a in sorted(used))+source
