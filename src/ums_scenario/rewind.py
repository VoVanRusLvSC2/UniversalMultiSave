"""Plan the handover between old mission threads and restored handlers."""

import hashlib
import re
import xml.etree.ElementTree as ET

from .source import clean


def rewind_handlers(code, adapter, lifecycle):
    """Stop only map-owned instances after backup. Reconnect placed-unit listeners on replacement."""
    source = clean(code)
    hooks = []
    install = []
    report = []
    registered = set(re.findall(r"\bUMS_RegisterTrigger\(\w+,(gt_\w+)\)", adapter))
    targets = sorted(
        t
        for t in registered
        if not t.lower().startswith("gt_ums")
        and not re.search(r"\bTriggerDestroy\(\s*" + t + r"\s*\)", source)
    )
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
    ids = sorted(set(re.findall(r"\b(?:UnitFromId|UMS_Placed)\((\d+)\)", source)), key=int)
    for i in range(0, len(ids), 40):
        install.append('    UMS_BindBatch("' + " ".join(ids[i : i + 40]) + '");')
    if ids:
        report.append(f"PlacedUnits\t{len(ids)}\tStable editor IDs")
    events = sorted(
        set(
            re.findall(
                r"(?m)^\s*TriggerAddEvent(UnitDied|UnitAttacked2)\((gt_\w+),\s*UnitRefFromUnit\(UnitFromId\((\d+)\)\)(,\s*null)?\);",
                source,
            )
        )
    )
    rebind = []
    for kind, target, uid, tail in events:
        if target not in registered:
            continue
        name = "umsrLast" + str(len(rebind) // 5)
        hooks.append(f"unit {name};")
        install.append(f"    {name}=UnitFromId({uid});")
        rebind += [
            f"    u=UMS_Placed({uid});",
            f"    if (u!=null && u!={name} && {target}!=null) {{",
            f"        TriggerAddEvent{kind}({target},UnitRefFromUnit(u){tail});",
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
        report.append(f"PlacedEvents\t{len(rebind) // 5}\tDeath and attack listeners")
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


def objective_pings(source, lifecycle):
    """Recreate only persistent markers with an unambiguous factory and a named destination."""
    lines = source.splitlines()
    markers = {}
    for i, line in enumerate(lines[:-1]):
        call = line.strip()
        fixed = re.fullmatch(
            r'PingCreate\(PlayerGroupAll\(\),\s*"\w+",\s*PointFromId\(\d+\),\s*Color(?:WithAlpha)?\([\d., ]+\),\s*0(?:\.0+)?\);',
            call,
        )
        campaign = re.fullmatch(
            r'libVCMI_gf_CreateObjectivePing\(true,\s*UnitGetPosition\(UnitFromId\((\d+)\)\),\s*StringExternal\("[\w/]+"\)\);',
            call,
        )
        angle = _angle_marker(call)
        if not (fixed or campaign or angle):
            continue
        match = re.fullmatch(
            r"\s*(gv_\w+(?:\.\w+|\[\d+\])*)\s*=\s*PingLastCreated\(\);\s*", lines[i + 1]
        )
        if not match:
            continue
        field = match[1]
        if field in markers:
            markers[field] = None
            continue
        if angle:
            key = "Marker" + hashlib.sha256(field.encode()).hexdigest()[:16]
            model, duration = angle
            call = (f'PingCreate(PlayerGroupAll(),{model},UMS_LoadPoint("{key}"),'
                    f'UMS_LoadColor("{key}"),{duration});')
        markers[field] = (
            call.replace("UnitFromId(", "UMS_Placed("),
            campaign[1] if campaign else None,
        )
    if "PingDestroyAll(" in clean(source):
        return "", []
    save = []
    load = []
    keys = []
    for field, recipe in markers.items():
        if not recipe:
            continue
        call, uid = recipe
        key = "Marker" + hashlib.sha256(field.encode()).hexdigest()[:16]
        allowed = f" && UMS_Placed({uid})!=null" if uid else ""
        save.append(f'    UMS_SaveBool("{key}Live",{field}>0);')
        save.append(f'    if ({field}>0) {{ UMS_PingState("{key}",{field},true); }}')
        load.extend(
            [
                f'    if (UMS_LoadBool("{key}Live")) {{',
                f"        if ({field}<=0{allowed}) {{",
                "            " + call,
                f"            {field}=PingLastCreated();",
                "        }",
                f'        if ({field}>0) {{ UMS_PingState("{key}",{field},false); }}',
                f"    }} else if ({field}>0) {{ PingDestroy({field}); {field}=0; }}",
            ]
        )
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
            *load,
            "}",
            "",
        ]
    ), keys
