"""Build AI schedules and reversible dynamic event bindings."""

import hashlib
import re

from .fields import AI_WAVES
from .source import block, clean, fields, gui_order, trigger_nodes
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


def _statement_end(text, start, end):
    """Recovery can include trailing comment trivia in a statement range."""
    from .parser.lexer import tokens
    return next((start+t.end for t in tokens(text[start:end]) if t.text == ";"), None)


def _periodic_site(fragment, owner, event="TriggerAddEventTimePeriodic"):
    """Use statement spans in the original text, including UTF-16 offsets."""
    import json
    from .frontend.recovery_ast import _worker_parser
    vm, _ = _worker_parser()
    value = vm.get("umsPeriodicSite")(fragment, owner, event)
    if not value:
        return None
    start, end, period, computed, domain = json.loads(value)
    if not computed and (not re.fullmatch(r"\d+(?:\.\d+)?", period) or float(period) <= 0):
        return None
    encoded = fragment.encode("utf-16-le")
    start = len(encoded[:2*start].decode("utf-16-le"))
    end = _statement_end(fragment, start, len(encoded[:2*end].decode("utf-16-le")))
    return (start, end, period, computed, domain) if end is not None else None


def _native_clock_reason(sites):
    """Explain a retained registration without including authored expressions."""
    if len(sites) != 1:
        return "multiple or unresolved periodic calls"
    args = sites[0]["args"]
    if len(args) != 3:
        return "unknown periodic signature"
    if args[2] not in ("c_timeGame","c_timeReal"):
        return "dynamic clock type"
    if not re.fullmatch(r"\d+(?:\.\d+)?", args[1]):
        return "computed period, requires capture at registration"
    if float(args[1]) <= 0:
        return "zero period, engine tick event"
    return "conditional or ambiguous registration"


def _timer_event(root, event, expression, key):
    """Clone the event parameter so unrelated XML references remain intact."""
    import xml.etree.ElementTree as ET
    params = event.findall("Parameter")
    if len(params) != 2 or any(p.get("Library") for p in params):
        return False
    if sum(1 for ref in root.iter("Event") if ref.get("Id")==event.get("Id")) != 1:
        return False
    pid = key[-8:].upper()
    if root.find(f"Element[@Type='Param'][@Id='{pid}']") is not None:
        return False
    # NativeLib TriggerAddEventTimer(trigger, timer).
    event.find("FunctionDef").set("Id", "00000049")
    event.remove(params[1])
    params[0].set("Id", pid)
    node = ET.SubElement(root,"Element",Type="Param",Id=pid)
    ET.SubElement(node,"ParameterDef",Type="ParamDef",Library="Ntve",Id="00000086")
    ET.SubElement(node,"CustomType",Type="timer")
    ET.SubElement(node,"ScriptCode").text = block(expression)
    return True


def bind_attack_clocks(root, code, *, script_entry=None, clock_keys=None):
    """Keep the phase of one periodic source without disturbing sibling events."""
    if "TriggerAddEventTimePeriodic" not in code and "TriggerAddEventTimeElapsed" not in code:
        return code, "", ""
    from .frontend.recovery_ast import index
    from collections import defaultdict
    tree = index(code)
    functions = tree["functions"]
    spans = defaultdict(list)
    callers = defaultdict(set)
    for begin, end, name in functions:
        spans[name].append((begin, end))
    for _, _, owner, target, _ in tree["calls"]:
        if 0 <= owner < len(functions):
            callers[target].add(functions[owner][2])

    def ancestors(*targets):
        reached = set(targets)
        queue = list(reached)
        while queue:
            for caller in callers.get(queue.pop(), ()):
                if caller not in reached:
                    reached.add(caller)
                    queue.append(caller)
        return reached

    waves = ancestors("AIAttackWaveSend", "AIWaveSend", "AIWaveSetType", "AIWaveSetTarget")
    event_readers = ancestors("EventTimer")
    source = clean(code)
    calls = {e.get("Id"): e for e in root.findall("Element[@Type='FunctionCall']")}
    names = re.findall(r"^trigger\s+(gt_\w+)\s*;", source, re.MULTILINE)
    nodes = trigger_nodes(names, root)
    startup = set()
    owners = defaultdict(list)
    periodic_owners = defaultdict(list)
    if script_entry:
        import json
        from .frontend.recovery_ast import _worker_parser, _parser_input
        vm, _ = _worker_parser()
        startup = set(json.loads(vm.get("umsStartupChain")(_parser_input(code), script_entry)))
    for site in tree["triggers"]:
        if 0 <= site["owner"] < len(functions):
            owner = functions[site["owner"]][2]
            if site["name"] in ("TriggerAddEventTimePeriodic","TriggerAddEventTimeElapsed"):
                periodic_owners[owner].append(site)
            if script_entry and site["name"] == "TriggerCreate":
                owners[site["handle"]].append((owner, site["callback"]))
    installs = []
    pending = 0
    report = []
    deletes = []
    for handler in spans:
        if not handler.startswith("gt_") or not handler.endswith("_Func"):
            continue
        name = handler[:-5]
        is_wave = handler in waves
        sources = periodic_owners.get(name+"_Init", ())
        once = len(sources)==1 and sources[0]["name"]=="TriggerAddEventTimeElapsed"
        event = "TriggerAddEventTimeElapsed" if once else "TriggerAddEventTimePeriodic"
        category = "ElapsedClock" if once else ("AttackClock" if is_wave else "PeriodicClock")
        if sources and event in spans:
            report.append(f"Native{category}\t0\t{name} (shadowed native)")
            continue
        if script_entry:
            init = name + "_Init"
            if init not in periodic_owners:
                continue
            if init not in startup or name not in names or owners[name] != [(init, handler)]:
                report.append(f"Native{category}\t0\t{name} (unproven startup or trigger owner)")
                continue
        else:
            if name not in nodes:
                continue
            node = nodes[name]
            # A trigger may also listen to region entry, exit or another
            # independent event. Match the unique periodic XML reference only.
            native_id = "BF7A3439" if once else "6D565EB4"
            refs = [ref for ref in node.findall("Event")
                    if ref.get("Id") in calls and calls[ref.get("Id")].find(
                        f"FunctionDef[@Library='Ntve'][@Id='{native_id}']") is not None]
            if len(refs) != 1:
                if refs:
                    report.append(f"Native{category}\t0\t{name} (multiple periodic sources)")
                continue
        sites = spans.get(name + "_Init", ())
        if len(sites) != 1 or len(spans[handler]) != 1 or handler in event_readers:
            report.append(f"Native{category}\t0\t{name} (ambiguous initializer or timer context)")
            continue
        start, stop = sites[0]
        # Recovery starts at the function identifier. Restore a synthetic
        # return type only for the isolated parse, then rebase its offsets.
        prefix = "void "
        tick = _periodic_site(prefix + code[start:stop], name, event)
        if not tick:
            retained = periodic_owners.get(name + "_Init", ())
            reason = _native_clock_reason(retained)
            line = retained[0]["line"] if retained else "?"
            report.append(f"Native{category}\t0\t{name} ({reason}, line {line})")
            continue
        # The runtime can freeze at most 768 timers simultaneously. Check
        # shared registry capacity again during installation.
        if len(installs) >= 768:
            report.append(f"Native{category}\t0\t{name} (clock budget)")
            continue
        begin, end, period, computed, domain = tick
        key = "WaveClock" + hashlib.sha256((name + "_" + period).encode()).hexdigest()[:14]
        replacement = ""
        if once:
            key = "OnceClock"+key[9:]
        if computed:
            expr = f"UMSA_PrepareClock({pending}, {period})"
            if script_entry or not _timer_event(root, calls[refs[0].get("Id")], expr, key):
                report.append(f"Native{category}\t0\t{name} (computed period, missing unique GUI event, line {periodic_owners[name+'_Init'][0]['line']})")
                continue
            replacement = f"TriggerAddEventTimer({name}, {expr});"
            installer = "UMSA_RunOnce" if once else "UMSA_RunClock"
            installs.append(f'    {installer}({name},"{key}",uaPendingPeriod[{pending}],uaPendingClock[{pending}],{domain});')
            pending += 1
        else:
            installer = "UMSA_Once" if once else "UMSA_Clock"
            installs.append(f'    {installer}({name},"{key}",{period},{domain});')
            if not script_entry:
                node.remove(refs[0])
        if domain == "c_timeReal":
            report.append(f"ClockDomain\t{domain}\t{name}")
        if clock_keys is not None:
            clock_keys[name]=key
        deletes.append((start - len(prefix) + begin, start - len(prefix) + end, replacement))
        report.append(f"{category}\t{'computed' if computed else period}\t{name}")
    if not installs:
        return code, "", "".join(x + "\n" for x in report)
    for start, end, replacement in sorted(deletes, reverse=True):
        code = code[:start] + replacement + code[end:]
    runtime = galaxy("PeriodicEvents") + "\n".join(installs) + "\n}\n"
    if any("UMSA_Once(" in line or "UMSA_RunOnce(" in line for line in installs):
        runtime = galaxy("ElapsedEvents") + "\n" + runtime
    if pending:
        runtime = galaxy("ComputedClocks").replace("@COUNT@", str(pending)) + runtime
    return code, runtime, "\n".join(report) + "\n"


def _binding_sites(text, snippet=False):
    """Match actual invocations across export formatting and XML trivia."""
    if "TriggerAddEvent" not in text:
        return []
    import json
    from .frontend.recovery_ast import _parser_input, _ranges, _worker_parser
    vm, _ = _worker_parser()
    masked = _parser_input(text)
    sites = json.loads(vm.get("umsBindingSites")(masked, snippet))
    _ranges(masked, dict(calls=sites, functions=[], preambles=[], nodes=[]))
    result = []
    for begin, end, name, args in sites:
        stop = _statement_end(text, begin, end)
        if stop is not None:
            result.append((begin, stop, (name[len("TriggerAddEvent"):], args[0], tuple(args[1:]))))
    return result


def bind_events(root, code):
    """Own only direct map custom registrations whose target and handle are stable."""
    from collections import Counter
    by_call = {}
    for e in root.findall("Element[@Type='FunctionCall']/ScriptCode"):
        for begin, end, key in _binding_sites(e.text or "", True):
            by_call.setdefault(key, []).append((e, begin, end))
    if not by_call:
        return code, "", ""
    matches = _binding_sites(code)
    counts = Counter(key for _, _, key in matches)
    source = clean(code)
    available = {s[0] for s in fields(source) if s[1] == "trigger"}
    helpers = []
    forwards = set()
    report = []
    io = []
    patches = []
    for begin, end, signature in matches:
        kind, target, parts = signature
        nodes = by_call.get(signature, [])
        if not nodes:
            continue
        args = ", ".join(parts)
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
            or counts[signature] != 1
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
        key = "UE20" + hashlib.sha256(repr((kind, target, args)).encode()).hexdigest()[:12]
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
        e, xml_start, xml_end = nodes[0]
        patches.append((begin, end, line, e, xml_start, xml_end))
        report.append("BoundEvent\t" + kind + "\t" + target + " via " + handle)
    for start, end, line, _, _, _ in reversed(patches):
        code = code[:start] + line + code[end:]
    for _, _, line, e, start, end in sorted(patches, key=lambda x: -x[4]):
        e.text = e.text[:start] + line + e.text[end:]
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
