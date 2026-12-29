"""Join Recovery use sets with independently proven window and control factories."""
from ..frontend.recovery_ast import index


def bind(source, report, raw, links, displaced, includes):
    split = {r.split("\t")[2] for r in report if r.startswith("SplitChild48\tControl\t")}
    if not split:
        return {}
    result = {}
    for path, kind, writes in index(source)["widgets"].get("decorations", ()):
        if path not in split or path in displaced or path in includes or links[path] in includes:
            continue
        if raw.get(path) != "c_triggerControlType" + kind:
            continue
        result[path] = kind
        effects = ",".join(writes) or "constructor"
        report.append(f"Decoration49\tControl\t{path}\t{links[path]}\t{kind}\t{effects}")
    return result


def describe(report, profiles):
    guarded={r.split("\t")[2] for r in report if r.startswith("CursorGuard49\t")}
    guarded -= {r.split("\t")[2] for r in report if r.startswith("CursorStartup49\t")}
    animated={r.split("\t")[2] for r in report if r.startswith("Decoration49\t") and "AnimatedWriteout" in r}
    for i, line in enumerate(report):
        parts = line.split("\t", 3)
        if len(parts) != 4 or parts[:2] != ["Partial", "Control"]:
            continue
        path = parts[2]
        if profiles.get(path) == "CheckBox":
            status="Partial" if path in guarded else "Supported"
            caveat=" External call may change dialog cursor." if path in guarded else ""
            report[i] = (f"{status}\tControl\t{path}\tStock checkbox with ordered form factory. "
                         "Mapped checked flag, layout and wildcard callback checked. External bank excluded." + caveat)
        elif path in profiles:
            status="Partial" if path in guarded else "Supported"
            caveat=" External call may change dialog cursor." if path in guarded else ""
            if path in animated:
                status="Partial"
                caveat+=" Writeout settings checked. Character position unavailable."
            detail = "Image, tint, tiling and blend journal" if profiles[path] == "Image" else "Localized caption journal presence"
            report[i] = (f"{status}\tControl\t{path}\tStock decoration with separate window and child factories. "
                         f"{detail}, per-seat flags, geometry and owner checked. No direct event bindings."+caveat)


def verify(words, ends, rows, raw, split):
    """Match both guards to the exact bank key and the final control expression."""
    from . import delayed_clicks
    delayed_clicks.verify(words, ends, rows)
    from ..presentation import binding_key
    verify_forms(words, ends, rows, raw, split)
    guards = {}
    projected = set()
    anchors = set()
    required_layout = set()
    panels = {}
    named = {}
    bindings = {r.split("\t")[2]:r.split("\t")[3].strip() for r in rows
                if r.startswith("LayoutBinding\tc_triggerControlTypePanel\t")}
    edges = {r.split("\t")[2]: r.split("\t")[4] for r in rows if r.startswith("WindowEdge49\t")}
    from .graph_controls import verified_routes
    routes = verified_routes(rows, projected_only=True)
    supported = {r.split("\t")[2] for r in rows if r.startswith("Supported\tControl\t")
                 and ("\tProjected stock control" in r or "\tStock decoration with separate window" in r or "\tStock checkbox with ordered" in r)}
    cursor={r.split("\t")[2] for r in rows if r.startswith("CursorGuard49\t")}
    supported.update(r.split("\t")[2] for r in rows if r.startswith("Partial\tControl\t")
                     and ("\tStock decoration with separate window" in r or "\tStock checkbox with ordered" in r) and r.split("\t")[2] in cursor)
    fixed = {}
    fixed_checks = {}
    for entry in rows:
        if not entry.startswith("FixedMeter50\t"):
            continue
        _,role,child,slot,baseline = entry.split("\t")
        if role!="Control" or child in fixed or child.count("[")!=1 or "[i0]" not in child or not slot.isdecimal():
            raise ValueError(f"Invalid fixed meter {child}")
        fixed[child]=slot,baseline.split(",")
    animated = {r.split("\t")[2] for r in rows if r.startswith("Partial\tControl\t")
                and "\tStock decoration with separate window" in r and "Character position unavailable" in r}
    supported.update(animated)
    for row in rows:
        if row.startswith("PanelAnchor49\t"):
            _, role, child, panel, layout = row.split("\t")
            if (role!="Control" or child not in edges or bindings.get(panel)!=layout
                    or "[" in child or "[" in panel or (child,panel) in anchors or child==panel):
                raise ValueError(f"Unproven stock panel for {child}")
            anchors.add((child,panel))
            key = '"' + binding_key(child,role) + '"'
            target = '"' + binding_key(panel,role) + '"'
            panels["UMS_AutoCheckFields",key] = f"k,{target},0,{layout},true"
            panels["UMSX_Prepare",key] = f"k,{target},{panel},{layout},false"
        if row.startswith("NamedAnchor49\t"):
            from ..analysis.ui_graph import grid_key
            _, role, child, anchor, limit = row.split("\t")
            if not limit.isdecimal() or int(limit)<1:
                raise ValueError("Invalid anchor capacity")
            key = '"' + binding_key(child, role) + '"'
            target = '"' + binding_key(anchor, role) + '"'
            if (role != "Control" or child == anchor or child not in edges or anchor not in edges
                    or target not in raw or key not in raw or not child.count("[")
                    or child.count("[") != anchor.count("[") or (child, anchor) in anchors):
                raise ValueError(f"Unproven named anchor for {child}")
            anchors.add((child, anchor))
            named["UMS_AutoCheckFields",key] = f"k,{grid_key(anchor)},0,true,i0<{limit}"
            named["UMSX_Prepare",key] = f"k,{grid_key(anchor)},{child},false,i0<{limit}"
        if row.startswith("GraphAnchor49\t"):
            _, role, child, anchor = row.split("\t")
            if (role != "Control" or (child, anchor) in anchors or child == anchor
                    or child not in edges or edges.get(anchor) != edges[child]):
                raise ValueError(f"Unproven layout anchor for {child}")
            anchors.add((child, anchor))
        if row.startswith("GraphControl49\t"):
            _, role, child, parent, kind, maker, writes, events = row.split("\t")
            key = '"' + binding_key(child, role) + '"'
            checkbox = kind == "CheckBox" and maker == "libNtve_gf_CreateDialogItemCheckBox"
            from ..analysis.control_plan import seat_meter
            meter = (kind=="ProgressBar" and events=="-" and seat_meter([maker],writes.split(","),[]))
            if child in fixed:
                from ..analysis.fixed_meters import meter_effects
                slot,baseline=fixed.pop(child)
                if kind!="ProgressBar" or events!="-" or not meter_effects([maker],writes.split(","),[],[],baseline):
                    raise ValueError(f"Incomplete meter effects {child}")
                meter=True
                for phase,flag in (("UMS_AutoCheckFields","true"),("UMSX_Prepare","false")):
                    fixed_checks[phase,key]=f"k,{child},i0,{slot},{flag}"
            if (role != "Control" or (not checkbox and not meter and kind not in {"Image", "Label", "Button"}) or child not in supported
                    or edges.get(child) != parent or key in guards or not maker or not writes
                    or raw.get(key) != (child, parent, "c_triggerControlType" + kind)
                    or any((child, fn) not in routes for fn in events.split(",") if fn != "-")):
                raise ValueError(f"Unproven projected control {child}")
            guards[key] = raw[key]
            projected.add(key)
            if "DialogControlSetPositionRelative" in writes.split(","):
                required_layout.add(child)
            supported.remove(child)
        if row.startswith("CheckedRoute49\t"):
            child = row.split("\t")[2]
            key = '"' + binding_key(child, "Control") + '"'
            if key not in guards:
                if child not in supported or key not in raw or child not in split or raw[key][2] != "c_triggerControlTypeCheckBox":
                    raise ValueError(f"Unproven checkbox {child}")
                guards[key] = raw[key]
                supported.remove(child)
        if not row.startswith("Decoration49\t"):
            continue
        _, role, child, parent, kind, effects = row.split("\t")
        key = '"' + binding_key(child, role) + '"'
        if (child in animated) != ("AnimatedWriteout" in effects.split(",")):
            raise ValueError(f"Incorrect writeout evidence {child}")
        native = "c_triggerControlType" + kind
        if (role != "Control" or kind not in {"Image", "Label"} or child not in supported
                or key in guards or raw.get(key) != (child, parent, native) or split.get(child) != parent):
            raise ValueError(f"Unproven decoration {child}")
        supported.remove(child)
        guards[key] = (child, parent, native)
    if {child for child, _ in anchors} != required_layout:
        raise ValueError("Missing or unexpected projected layout edge")
    if named or any(guards[k][2]=="c_triggerControlTypeProgressBar" for k in projected):
        from ..templates import galaxy
        from ..parser.lexer import tokens
        template = "".join(t.text for t in tokens(galaxy("GraphControl49")))
        if "".join(words).count(template) != 1:
            raise ValueError("Changed projected control runtime")
    if supported or fixed:
        raise ValueError("Missing decoration evidence")
    # Builder guards are verified separately. Only Raw48 builders have
    # a seat record compatible with the stock sampler.
    builders = {}
    for row in rows:
        if row.startswith("BuilderControl49\t"):
            _, _, field, owner, native, codec, writes = row.split("\t")
            if codec == "Raw48":
                builders['"' + binding_key(field, "Control") + '"'] = (field, owner, native)
    registered = {r[2]: (r[4], r[5].split(",")) for line in rows
                  if line.startswith("RegisteredControl49\t") for r in [line.split("\t")]}
    sample_tags = ("StockSample49\t", "RegisteredSample50\t")
    if not guards and not builders and not registered and not any(r.startswith(sample_tags) for r in rows):
        return
    history = {'"' + binding_key(r.split("\t")[2], "Control") + '"' for r in rows if r.startswith("Displaced48\t")}
    samples = {}
    registered_keys = set()
    for row in rows:
        if not row.startswith(sample_tags):
            continue
        _,role,child,kind,flags=row.split("\t")
        key = '"' + binding_key(child, role) + '"'
        native = "c_triggerControlType"+kind
        builder = builders.get(key)
        built = builder is not None and builder == raw.get(key) and builder[0]==child and builder[2]==native
        independent = key in projected and guards[key][2]==native
        proven = independent or built
        if row.startswith("RegisteredSample50\t"):
            from ..analysis.control_plan import ControlPlan
            registered_keys.add(key)
            target, writes = registered.get(child, (None, ()))
            maker = "libNtve_gf_CreateDialogItem"+kind
            plan = ControlPlan.from_effects(child, native, ([maker], writes, (), (), ()))
            # The report can contain seeded setters as well. Each sampled bit
            # must correspond to an actual write on this exact factory.
            mask = plan.writable_sample_bits()
            proven = (target == native and "[" not in child and kind in {"Label", "Image"}
                      and flags.isdecimal() and (int(flags) & mask)==int(flags))
        if (role!="Control" or not proven or key in history
                or not flags.isdecimal() or int(flags)<=0):
            raise ValueError(f"Unknown stock sample {child}")
        for phase, suffix in (("UMS_AutoSave",f"{child},{native},{flags}"),
                              ("UMS_AutoCheckFields",f"0,{native},{flags},true"),
                              ("UMSX_Prepare",f"{child},{native},{flags},false")):
            if (phase,key) in samples:
                raise ValueError(f"Duplicate stock sample {child}")
            samples[phase,key] = "k," + suffix
    if samples:
        from ..templates import galaxy
        from ..parser.lexer import tokens
        template = "".join(t.text for t in tokens(galaxy("StockSample49")))
        if "".join(words).count(template) != 1:
            raise ValueError("Changed stock sampling runtime")
    history_checks = {(phase, k) for k in projected & history for phase in ("UMS_AutoCheckFields", "UMSX_Prepare")}
    pending = {(phase, k) for k in guards for phase in ("UMS_AutoCheckFields", "UMSX_Prepare")}
    for i, phase in enumerate(words):
        if phase not in {"UMS_AutoCheckFields", "UMSX_Prepare", "UMS_AutoSave"} or words[i+1:i+2] != ["("]:
            continue
        start = ends[i+1]+1
        if words[start] != "{":
            continue
        key = None
        for j in range(start+1, ends[start]):
            if words[j-1] == "=" and words[j].startswith('"A'):
                key = words[j]
            if words[j] == "UMSF50_FixedMeter":
                if words[j-1] != "!" or fixed_checks.pop((phase,key),None) != "".join(words[j+2:ends[j+1]]):
                    raise ValueError("Invalid literal progress guard")
            if words[j] == "UMSF49_NamedAnchor":
                if (words[j-1] != "!" or named.pop((phase,key),None) != "".join(words[j+2:ends[j+1]])
                        or (phase=="UMSX_Prepare" and "UMSX_EndLayout" not in words[start:j])):
                    raise ValueError("Invalid named anchor guard")
            if words[j] == "UMSF49_PanelAnchor":
                if (words[j-1] != "!" or panels.pop((phase,key),None) != "".join(words[j+2:ends[j+1]])
                        or (phase=="UMSX_Prepare" and "UMSX_EndLayout" not in words[start:j])):
                    raise ValueError("Invalid panel anchor guard")
            if words[j] in {"UMSF49_SampleLive","UMSF49_SampleRecord"}:
                if key in registered_keys:
                    if phase=="UMS_AutoCheckFields":
                        guard = 'if(UMS_LoadInt(k+"Slot47")==2&&(UMS_LoadInt(k+"Raw48")==1||!'
                        if not "".join(words[max(0,j-32):j]).endswith(guard):
                            raise ValueError("Missing registered sample slot guard")
                    elif phase=="UMS_AutoSave":
                        if not "".join(words[max(0,j-14):j]).endswith('UMS_SaveInt(k+"Slot47",2);if(!'):
                            raise ValueError("Sample outside live registered capture")
                if ((phase=="UMS_AutoSave") != (words[j]=="UMSF49_SampleLive") or words[j-1]!="!"
                        or samples.pop((phase,key),None)!="".join(words[j+2:ends[j+1]])):
                    raise ValueError("Invalid stock property sample")
            if words[j] == "UMSF49_GraphHistory":
                if (phase, key) not in history_checks:
                    raise ValueError("Unexpected history guard")
                _, parent, native = guards[key]
                flag = "true" if phase == "UMS_AutoCheckFields" else "false"
                if "".join(words[j+2:ends[j+1]]) != f"k,{parent},{native},{flag}" or words[j-1] != "!":
                    raise ValueError("Wrong history guard")
                history_checks.remove((phase, key))
            if words[j] not in {"UMSF49_Decoration", "UMSF49_GraphControl", "UMSF50_Meter"}:
                continue
            if (phase, key) not in pending or (words[j] != "UMSF49_Decoration") != (key in projected):
                raise ValueError("Unexpected decoration guard")
            child, parent, native = guards[key]
            if (words[j]=="UMSF50_Meter") != (native=="c_triggerControlTypeProgressBar"):
                raise ValueError(f"Incorrect progress guard for {child}")
            args = f"k,0,0,{native},true" if phase == "UMS_AutoCheckFields" else f"k,{child},{parent},{native},false"
            if "".join(words[j+2:ends[j+1]]) != args or words[j-1] != "!":
                raise ValueError(f"Wrong decoration guard for {child}")
            pending.remove((phase, key))
    if fixed_checks:
        raise ValueError('Missing fixed meter checks')
    if named:
        raise ValueError("Missing named anchor guard")
    if panels:
        raise ValueError("Missing panel anchor guard")
    if samples:
        raise ValueError("Missing stock property sample")
    if history_checks:
        raise ValueError("Missing history guard")
    if pending:
        raise ValueError("Missing decoration guard")


def verify_forms(words, ends, rows, raw, split):
    """Check that the packed window factory retained the original control order."""
    from ..presentation import binding_key
    forms = {}
    for row in rows:
        if not row.startswith("StockForm49\t"):
            continue
        _, role, owner, total, names = row.split("\t")
        fn = "UMSX_UI"+binding_key(owner, "Dialog")
        if role != "Dialog" or fn in forms or not total.isdecimal():
            raise ValueError(f"Bad stock form {owner}")
        forms[fn] = owner, int(total), names.split(",")
    if not forms:
        return
    seen = set()
    for i, fn in enumerate(words):
        if fn not in forms or words[i-1] != "void" or words[i+1:i+4] != ["(", ")", "{"]:
            continue
        owner, total, fields = forms[fn]
        names = []
        calls = 0
        allowed = {"if", "DialogCreate", "DialogLastCreated", "StringExternal", "StringToText",
                   "Color", "ColorWithAlpha", "DataTableSetString",
                   *("UMSX_libNtve_gf_CreateDialogItem"+kind for kind in ("Label","Button","CheckBox"))}
        for j in range(i+4, ends[i+3]):
            if words[j+1]=="(" and words[j].isidentifier() and words[j] not in allowed:
                raise ValueError(f"Unexpected call {words[j]} in stock form {owner}")
            if not words[j].startswith("UMSX_libNtve_gf_CreateDialogItem"):
                continue
            calls += 1
            if words[j+1:j+4] != ["(",owner,","]:
                raise ValueError(f"Wrong form owner {owner}")
            if words[j-1] != "=":
                if not words[j].endswith("Label"):
                    raise ValueError(f"Unclaimed interactive control in {owner}")
                continue
            child = words[j-2]
            key = '"' + binding_key(child,"Control") + '"'
            kind = words[j].replace("UMSX_libNtve_gf_CreateDialogItem","c_triggerControlType")
            if raw.get(key) != (child, owner, kind) or split.get(child) != owner:
                raise ValueError(f"Wrong stock control {child}")
            names.append(child)
        if calls != total or names != fields or fn in seen:
            raise ValueError(f"Changed stock form order for {owner}")
        seen.add(fn)
    if seen != forms.keys():
        raise ValueError("Missing stock form factory")
