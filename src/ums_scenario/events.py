"""Build AI schedules and reversible dynamic event bindings."""

import hashlib
import re

from .fields import AI_WAVES
from .source import arguments, clean, fields, gui_order, trigger_nodes
from .templates import galaxy

AI_HOOKS = galaxy("AIHooks")


def ai_workers(runtime, adapter):
    """Wrap AI calls only in converted action bodies, keeping the XML and export identical."""
    if AI_WAVES not in adapter or not runtime:
        return runtime, adapter, 0
    hits = list(re.finditer(r"\b(AISetAPM|AICampaignStart)\s*(?=\()", clean(runtime)))
    if not hits:
        return runtime, adapter, 0
    for hit in reversed(hits):
        name = "UMSA_Rate" if hit[1] == "AISetAPM" else "UMSA_Start"
        runtime = runtime[: hit.start()] + name + runtime[hit.end() :]
    adapter = adapter.replace(
        "            UMSA_CaptureWaves(p,prefix);",
        r"""            if (uaRateKnown[p]) {
                UMS_SaveBool(prefix+"rateSet",true);
                UMS_SaveInt(prefix+"rate",uaRate[p]);
            }
            UMSA_CaptureWaves(p,prefix);""",
    )
    adapter = adapter.replace(
        "                    matched+=1;",
        r"""                    matched+=1;
                    uaRateKnown[p]=false;
                    if (UMS_LoadBool(prefix+"rateSet")) { UMSA_Rate(p,UMS_LoadInt(prefix+"rate")); }""",
    )
    return AI_HOOKS + runtime, adapter, len(hits)


def bind_attack_clocks(root, code):
    """Keep the phase of single-event periodic handlers, including AI attacks."""
    source = clean(code)
    if "TriggerAddEventTimePeriodic(" not in source:
        return code, "", ""
    helpers = {
        m[1]: m[2]
        for m in re.finditer(
            r"^\w+ (gf_\w+)\s*\([^;\n]*\)\s*\{(.*?)^\}", source, re.MULTILINE | re.DOTALL
        )
    }
    waves = {"AIAttackWaveSend", "AIWaveSend", "AIWaveSetType", "AIWaveSetTarget"}
    edges = {n: set(re.findall(r"\b(\w+)\s*\(", body)) for n, body in helpers.items()}
    while True:
        extra = {name for name, targets in edges.items() if targets & waves} - waves
        if not extra:
            break
        waves.update(extra)
    calls = {e.get("Id"): e for e in root.findall("Element[@Type='FunctionCall']")}
    names = re.findall(r"^trigger\s+(gt_\w+)\s*;", source, re.MULTILINE)
    nodes = trigger_nodes(names, root)
    pattern = r"^bool (gt_\w+)_Func\s*\(bool testConds,\s*bool runActions\)\s*\{(.*?)^\}"
    installs = []
    report = []
    deletes = []
    for m in re.finditer(pattern, source, re.MULTILINE | re.DOTALL):
        name = m[1]
        if name not in nodes:
            continue
        is_wave = bool(set(re.findall(r"\b(\w+)\s*\(", m[2])) & waves)
        category = "AttackClock" if is_wave else "PeriodicClock"
        node = nodes[name]
        refs = node.findall("Event")
        if len(refs) != 1 or refs[0].get("Id") not in calls:
            continue
        event = calls[refs[0].get("Id")]
        if event.find("FunctionDef[@Library='Ntve'][@Id='6D565EB4']") is None:
            continue
        init = re.search(
            r"^void " + name + r"_Init\s*\(\)\s*\{(.*?)^\}", source, re.MULTILINE | re.DOTALL
        )
        if not init:
            continue
        tick = re.search(
            r"(?m)^[ \t]*TriggerAddEventTimePeriodic\("
            + name
            + r",\s*(\d+(?:\.\d+)?),\s*c_timeGame\);[ \t]*$",
            init[1],
        )
        if not tick or float(tick[1]) <= 0 or "EventTimer(" in m[2]:
            report.append(f"Native{category}\t0\t{name} (unsupported event)")
            continue
        # Leave headroom for the map's own registrations and never truncate silently.
        if len(installs) >= 96:
            report.append(f"Native{category}\t0\t{name} (clock budget)")
            continue
        period = tick[1]
        key = "WaveClock" + hashlib.sha256((name + "_" + period).encode()).hexdigest()[:14]
        installs.append(f'    UMSA_Clock({name},"{key}",{period});')
        deletes.append((init.start(1) + tick.start(), init.start(1) + tick.end()))
        node.remove(refs[0])
        report.append(f"{category}\t{period}\t{name}")
    if not installs:
        return code, "", "".join(x + "\n" for x in report)
    for start, end in sorted(deletes, reverse=True):
        code = code[:start] + code[end:]
    runtime = galaxy("PeriodicEvents") + "\n".join(installs) + "\n}\n"
    return code, runtime, "\n".join(report) + "\n"


def bind_events(root, code):
    """Own only direct map custom registrations whose target and handle are stable."""
    pattern = (
        r"(?m)^[ \t]*TriggerAddEvent(Timer|DialogControl)\(\s*(gt_\w+)\s*,"
        r"\s*([^;\n]+?)\s*\);[ \t]*$"
    )
    source = clean(code)
    available = {s[0] for s in fields(source) if s[1] == "trigger"}
    by_call = {}
    for e in root.findall("Element[@Type='FunctionCall']/ScriptCode"):
        for m in re.finditer(pattern, clean(e.text or "")):
            by_call.setdefault(m.groups(), []).append((e, m))
    matches = list(re.finditer(pattern, source))
    helpers = []
    forwards = set()
    report = []
    io = []
    patches = []
    for m in matches:
        kind, target, args = m.groups()
        nodes = by_call.get(m.groups(), [])
        if not nodes:
            continue
        parts = arguments(args)
        timer = kind == "Timer"
        handle = parts[0] if timer else parts[1] if len(parts) == 3 else ""
        valid = bool(re.fullmatch(r"gv_\w+(?:\.lv_\w+|\[\d+\])*", handle))
        if not timer:
            valid = (
                valid
                and bool(re.fullmatch(r"c_playerAny|\d+", parts[0]))
                and bool(re.fullmatch(r"c_triggerControlEventType\w+", parts[2]))
            )
        if (
            len(nodes) != 1
            or sum(x.groups() == m.groups() for x in matches) != 1
            or not valid
            or target not in available
            or (timer and len(parts) != 1)
            or not re.search(
                r"^bool " + target + r"_Func\s*\(bool testConds,\s*bool runActions\)",
                source,
                re.MULTILINE,
            )
            or re.search(r"\bTriggerDestroy\s*\(\s*" + target + r"\s*\)", source)
            or (not timer and re.search(r"\bDialog(?:Control)?Destroy(?:All)?\s*\(", source))
        ):
            report.append(
                "NativeEvent\t" + kind + "\t" + target + " (unsafe or ambiguous registration)"
            )
            continue
        index = len(helpers) + 1
        key = "UE20" + hashlib.sha256(repr(m.groups()).encode()).hexdigest()[:12]
        label = f"UMSE_{index}"
        forwards.add(f"bool {target}_Func(bool testConds,bool runActions);")
        # A proxy preserves native event accessors. Disable it before replacing the binding.
        helpers.append(f"""
trigger {label}Proxy;
// Forward native event parameters only while the map endpoint is enabled.
bool {label}Event(bool testConds,bool runActions) {{
    if (UMS_IsLoading() || !TriggerIsEnabled({target})) {{ return false; }}
    return {target}_Func(testConds,runActions);
}}
// Only this adapter-owned listener can be removed or recreated.
void {label}Bind(bool enabled) {{
    if ({label}Proxy!=null) {{
        TriggerDestroy({label}Proxy);
        {label}Proxy=null;
    }}
    if (enabled && {target}!=null && {handle}{"!=null" if timer else ">0"}) {{
        {label}Proxy=TriggerCreate("{label}Event");
        TriggerAddEvent{kind}({label}Proxy,{args});
    }}
}}
""")
        io.append(
            f'    if (save) {{ UMS_SaveBool("{key}",{label}Proxy!=null); }} else {{ {label}Bind(UMS_LoadBool("{key}")); }}'
        )
        line = label + "Bind(true);"
        e, original = nodes[0]
        patches.append((m.start(), m.end(), "    " + line, e, original, line))
        report.append("BoundEvent\t" + kind + "\t" + target + " via " + handle)
    for start, end, line, _, _, _ in reversed(patches):
        code = code[:start] + line + code[end:]
    for _, _, _, e, m, line in sorted(patches, key=lambda x: -x[4].start()):
        e.text = e.text[: m.start()] + "    " + line + e.text[m.end() :]
    if not helpers:
        return code, "", "".join(x + "\n" for x in report)
    definitions = (
        "\n".join(sorted(forwards) + helpers)
        + """
// Rebind listeners once the mission has recovered its variables and controls.
void UMSE_IO(bool save) {
"""
        + "\n".join(io)
        + "\n}\n"
    )
    return code, definitions, "\n".join(report) + "\n"
