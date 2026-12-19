"""Prepare an editable map copy, or inspect its checkpoint coverage."""

import argparse
import re
import shutil
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

from ums_scenario.events import ai_workers, bind_attack_clocks, bind_events
from ums_scenario.fields import generate, named_variables, window_templates
from ums_scenario.films import CINEMA, film_source, instrument, local_films
from ums_scenario.presentation import (
    OBS_CALL,
    gate_events,
    observe_actions,
    observed_calls,
    visual_bindings,
)
from ums_scenario.rewind import objective_pings, rewind_handlers, rewrite_conditions
from ums_scenario.source import (
    TYPES,
    arguments,
    block,
    clean,
    fields,
    read,
    shape,
    symbol,
)
from ums_scenario.templates import Lifecycle
from ums_scenario.waits import (
    expand_waits,
    flatten_calls,
    frame_io,
    guard_waits,
    helper_graph,
    prune_actions,
    restart_bind,
    restart_hooks,
    wait_worker,
)

# Public API used by build_labs.py, the Windows wizard and standalone tooling.
__all__ = [
    "PLAYER_SLOTS",
    "TYPES",
    "analyze",
    "arguments",
    "bank_names",
    "bind",
    "block",
    "clean",
    "coverage",
    "expand",
    "fields",
    "flatten_calls",
    "frame_io",
    "generate",
    "guard_waits",
    "helper_graph",
    "observe_actions",
    "player_slots",
    "read",
    "restart_bind",
    "restart_hooks",
    "shape",
    "wait_worker",
    "window_templates",
]
PLAYER_SLOTS = range(1, 16)


def player_slots(source, override=None):
    """Read the User rows from the v39 MapInfo stream, leaving the map untouched."""
    if override is not None:
        slots = tuple(sorted(set(override)))
        if not slots or any(n not in PLAYER_SLOTS for n in slots):
            raise ValueError("Specify human slots from 1 to 15.")
        return slots
    import struct

    path = source / "MapInfo"
    if not path.is_file():
        raise ValueError("Missing MapInfo. Specify human slots with --players 1,2.")
    data = path.read_bytes()
    pos = 24

    def take(n):
        nonlocal pos
        start = pos
        pos += n
        if pos > len(data):
            raise ValueError("Truncated MapInfo.")
        return data[start:pos]

    def u32():
        return int.from_bytes(take(4), "little")

    def string():
        take(data.index(0, pos) - pos + 1)

    def short():
        take(int.from_bytes(take(2), "little"))

    try:
        if data[:8] != b"IpaM" + struct.pack("<I", 39):
            raise ValueError("Unsupported MapInfo version.")
        for _ in range(2):
            mode = u32()
            if mode > 2:
                raise ValueError("Invalid MapInfo mode.")
            if mode == 2:
                string()
        string()
        string()
        take(8)
        string()
        string()
        take(24)
        string()
        short()
        take(24)
        string()
        short()
        short()
        take(4 + 20 + 1)
        authors = u32()
        if authors > 999:
            raise ValueError("Invalid author count.")
        for _ in range(authors):
            string()
            take(12)
        short()
        count = u32()
        if not 1 <= count <= 16:
            raise ValueError("Invalid player count.")
        seats = {}
        for _ in range(count):
            seat = take(1)[0]
            role = u32()
            if role > 4 or seat > 16 or seat in seats:
                raise ValueError("Invalid player table.")
            seats[seat] = role
            take(4)
            string()
            take(12)
            string()
        return player_slots(source, [n for n, role in seats.items() if role == 1])
    except ValueError as exc:
        raise ValueError(f"{exc} Confirm the human slots with --players 1,2.") from exc


def bank_names(map_id):
    """Match ums_bankFile byte for byte. SC2 preloads require literal names."""
    if not re.fullmatch(r"[A-Za-z0-9_]{1,48}", map_id):
        raise ValueError("Choose a literal map ID of 1–48 letters, digits or underscores.")
    base = "UMS" + map_id.replace("0", "00").replace("_", "0X")
    return base + "A", base + "B"


def register_banks(root, map_id, slots=PLAYER_SLOTS):
    """Replace only UMS-owned preloads. Preserve campaign-specific banks."""
    names = bank_names(map_id)
    for entry in list(root.findall("Bank")):
        if entry.get("Name") in (*names, "UniversalMultiSave", "UniversalMultiSaveB"):
            root.remove(entry)
    for slot in slots:
        for name in names:
            ET.SubElement(root, "Bank", Name=name, Player=str(slot))


def literal_preloads(root, trigger, load, map_id, slots=PLAYER_SLOTS):
    """Create an editable map-owned preload helper so saving in SC2 preserves BankList."""
    names = bank_names(map_id)
    # Maps such as the demo may already preload all slots directly in this trigger.
    nodes = {
        e.get("Id"): e
        for e in root.findall("Element")
        if e.get("Type") in ("Param", "FunctionCall")
    }
    existing = []
    for action in trigger.findall("Action"):
        call = nodes.get(action.get("Id"))
        if call is None or call.find("FunctionDef[@Library='Ntve'][@Id='7D278C76']") is None:
            continue
        args = call.findall("Parameter")
        if len(args) != 2 or any(a.get("Id") not in nodes for a in args):
            continue
        name, slot = (nodes[a.get("Id")].findtext("Value") for a in args)
        if name in names and slot and slot.isdigit():
            existing.append((name, int(slot)))
    required = {(name, p) for name in names for p in slots}
    if set(existing) == required and len(existing) == len(required):
        return
    if existing:
        raise ValueError(
            "Remove partial or duplicate map bank preloads before generating the copy."
        )
    helper = "AB220000"
    used = {e.get("Id") for e in root.findall("Element")}
    serial = 0

    def add(kind):
        nonlocal serial
        uid = f"{0xAB220000 + serial:08X}"
        serial += 1
        if uid in used:
            raise ValueError("Preload ID collision. Start from the original map.")
        return ET.SubElement(root, "Element", Type=kind, Id=uid)

    fn = add("FunctionDef")
    ET.SubElement(fn, "Identifier").text = "UMSMapBanks"
    ET.SubElement(fn, "FlagAction")
    root.find("Root").insert(0, ET.Element("Item", Type="FunctionDef", Id=helper))
    for name in names:
        for slot in slots:
            call = add("FunctionCall")
            ET.SubElement(fn, "FunctionCall", Type="FunctionCall", Id=call.get("Id"))
            ET.SubElement(call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="7D278C76")
            for key, kind, value in [("437A2BAF", "string", name), ("6B3940B7", "int", str(slot))]:
                arg = add("Param")
                ET.SubElement(call, "Parameter", Type="Param", Id=arg.get("Id"))
                ET.SubElement(arg, "ParameterDef", Type="ParamDef", Library="Ntve", Id=key)
                ET.SubElement(arg, "Value").text = value
                ET.SubElement(arg, "ValueType", Type=kind)
    call = add("FunctionCall")
    ET.SubElement(call, "FunctionDef", Type="FunctionDef", Id=helper)
    trigger.insert(
        list(trigger).index(load), ET.Element("Action", Type="FunctionCall", Id=call.get("Id"))
    )


def bind(source, destination, dialogs, controls, verify_export=None):
    """Generate an adapter without modifying the input export."""
    review = destination.with_suffix(".tsv")
    paths = [p.resolve() for p in (source, destination, review, verify_export) if p]
    if len(set(paths)) != len(paths):
        raise ValueError("Choose distinct input, output and report paths.")
    code, report = generate(
        read(source), dialogs, controls, read(verify_export) if verify_export else None
    )
    destination.write_text(code, "utf8")
    review.write_text(report, "utf-8-sig")


def retain(root, code):
    """Replace standard GUI destruction with visibility actions in the copy only."""
    elements = {e.get("Id"): e for e in root.findall("Element")}
    used = {e.get("Id") for e in root.iter()}

    def allocate(kind):
        number = 0xAB170010 + len(used)
        while f"{number:08X}" in used:
            number += 1
        uid = f"{number:08X}"
        used.add(uid)
        return ET.SubElement(root, "Element", Type=kind, Id=uid)

    for name, old, new, first, group, visible in [
        ("Dialog", "F4B5BEE7", "72C1FB76", "CB9F19F9", "FF091149", "25A88BC6"),
        ("DialogControl", "6BA3F195", "E37ACA0E", "21F36F40", "0EAACCBD", "3A302059"),
    ]:
        count = 0
        for e in elements.values():
            fn = e.find(f"FunctionDef[@Library='Ntve'][@Id='{old}']")
            if fn is None:
                continue
            count += 1
            fn.set("Id", new)
            elements[e.find("Parameter").get("Id")].find("ParameterDef").set("Id", first)
            for key in [group, visible]:
                arg = allocate("Param")
                ET.SubElement(e, "Parameter", Type="Param", Id=arg.get("Id"))
                ET.SubElement(arg, "ParameterDef", Type="ParamDef", Library="Ntve", Id=key)
                if key == group:
                    call = allocate("FunctionCall")
                    ET.SubElement(
                        call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000192"
                    )
                    ET.SubElement(arg, "FunctionCall", Type="FunctionCall", Id=call.get("Id"))
                else:
                    ET.SubElement(arg, "Value").text = "false"
                    ET.SubElement(arg, "ValueType", Type="bool")
        pat = (
            r"^([ \t]*)"
            + name
            + r"Destroy\(((?:gv_|EventDialogControl|DialogLastCreated)[^;\n]+)\);"
        )
        if len(re.findall(pat, clean(code), re.MULTILINE)) != count:
            raise ValueError("Mixed or stale destroy calls. Review the map without --retain-ui.")
        code = re.sub(
            pat,
            r"\1" + name + r"SetVisible(\2, PlayerGroupAll(), false);",
            code,
            flags=re.MULTILINE,
        )
    return code


def local_sources(source):
    """Resolve includes inside the map only. External paths are read-only boundaries."""
    galaxy = {
        p.relative_to(source).as_posix().lower(): p
        for p in source.rglob("*")
        if p.is_file()
        and p.suffix.lower() == ".galaxy"
        and p.resolve().is_relative_to(source.resolve())
    }
    pending = [galaxy["mapscript.galaxy"]]
    files = {}
    missing = set()
    while pending:
        path = pending.pop()
        if path in files:
            continue
        data = read(path)
        files[path] = data
        mask = clean(data)
        for match in re.finditer(r'(?mi)^[ \t]*include\s+"([^"\n]+)"', data):
            if "include" not in mask[match.start() : match.end()].lower():
                continue
            name = match[1].lower().replace("\\", "/")
            if not name.endswith(".galaxy"):
                name += ".galaxy"
            if name.endswith("liba55e0401.galaxy"):
                continue
            base = path.parent.relative_to(source).as_posix()
            opts = (str(Path(base, name).as_posix()), name, "base.sc2data/" + name)
            local = next((galaxy[k] for k in opts if k in galaxy), None)
            if local is None:
                missing.add(name)
            else:
                pending.append(local)
    return files, sorted(missing)


def layout_frames(node, parent=""):
    """Yield named frame paths in document order without retaining other layouts."""
    for child in node:
        current = parent
        if child.tag == "Frame":
            current = (parent + "/" + child.get("name", "")).strip("/")
            yield {
                "path": current,
                "parent": parent,
                "type": child.get("type"),
                "template": child.get("template"),
            }
        yield from layout_frames(child, current)


def coverage(source, dependencies=()):
    """Inventory local scripts and layout frames without modifying the input map."""
    import collections

    files, external = local_sources(source)
    result = {"externalIncludes": external, "files": {}, "layouts": {}, "risks": []}
    # Resolve declarations for review only. Never copy or instrument dependency code.
    result["externalDeclarations"] = {}
    for dependency in dependencies:
        for path in sorted(dependency.rglob("*.galaxy")):
            if not path.resolve().is_relative_to(dependency.resolve()):
                continue
            relative = path.relative_to(dependency).as_posix()
            names = re.findall(
                r"(?m)^[ \t]*(?:native\s+)?\w+\s+(\w+)\s*\([^;{}]*\)\s*[;{]", clean(read(path))
            )
            result["externalDeclarations"][dependency.name + "/" + relative] = sorted(set(names))
    result["guiCustomBlocks"] = 0
    if (source / "Triggers").is_file():
        root = ET.parse(source / "Triggers")
        result["guiCustomBlocks"] = len(root.findall("Element/ScriptCode"))
    for path, raw in files.items():
        if path.name.lower() == "mapscript.galaxy" and "void libA55E0401_InitLib (" in raw:
            pos = raw.find("// Global Structures", raw.index("void libA55E0401_InitLib ("))
            if pos >= 0:
                raw = raw[pos:]
        code = clean(raw)
        funcs = {}
        for m in re.finditer(r"(?m)^\w+\s+(\w+)\s*\([^;{}]*\)\s*\{", code):
            depth = 1
            for b in re.finditer(r"[{}]", code[m.end() :]):
                depth += 1 if b[0] == "{" else -1
                if depth == 0:
                    break
            if depth:
                result["risks"].append("Incomplete function " + m[1])
                continue
            calls = re.findall(r"\b(\w+)\s*\(", code[m.end() : m.end() + b.start()])
            funcs[m[1]] = {
                "calls": sorted(set(calls) - {"if", "while", "for", "switch"}),
                "waits": calls.count("Wait"),
            }
        result["files"][path.relative_to(source).as_posix()] = {
            "functions": funcs,
            "globals": sorted(set(re.findall(r"\bgv_\w+", code))),
            "observedCalls": dict(collections.Counter(m[1] for m in OBS_CALL.finditer(code))),
            "aiCalls": sorted(set(re.findall(r"\b(?:AI|lib\w+_gf_AI)\w+(?=\s*\()", code))),
            "bindings": [
                raw[m.start() : m.end()].strip()
                for m in re.finditer(
                    r"\bDialogControl(?:Hookup\w*|CreateFromTemplate)\s*\([^;\n]*\)", code
                )
            ],
        }
    for path in sorted(source.rglob("*")):
        if path.suffix.lower() != ".sc2layout" or not path.is_file():
            continue
        try:
            xml = ET.parse(path)
        except ET.ParseError as exc:
            result["risks"].append(str(path.relative_to(source)) + " " + str(exc))
            continue
        info = {"includes": [e.get("path") for e in xml.iter("Include")]}

        info["frames"] = list(layout_frames(xml.getroot()))
        result["layouts"][path.relative_to(source).as_posix()] = info
    frame_index = {}
    for layout, info in result["layouts"].items():
        for frame in info["frames"]:
            full = frame["path"]
            for alias in {full, Path(layout).stem + "/" + full, full.split("/")[-1]}:
                frame_index.setdefault(alias, []).append([layout, full])
    result["layoutBindings"] = []
    for path, info in result["files"].items():
        for binding in info["bindings"]:
            target = re.search(r'"([^"]+)"\s*\)$', binding)
            literal = target[1] if target else ""
            matches = frame_index.get(literal.lstrip("$"), [])
            result["layoutBindings"].append(
                {
                    "file": path,
                    "call": binding,
                    "matches": matches,
                    "status": "Matched"
                    if len(matches) == 1
                    else "Ambiguous"
                    if matches
                    else "External or dynamic",
                }
            )
    return result


def analyze(source, destination=None, dependencies=()):
    """Run the actual conversion in an isolated folder and retain only JSON."""
    import json

    source = source.resolve()
    target = (destination or source.with_suffix(".analysis.json")).resolve()
    if source in target.parents or target.exists():
        raise ValueError("Choose a new report outside the source map.")
    if any(p.is_symlink() for p in source.rglob("*")):
        raise ValueError("Symbolic links are not supported.")
    result = coverage(source, dependencies)
    with tempfile.TemporaryDirectory(dir=target.parent) as temp:
        probe = Path(temp) / "Check.SC2Map"
        try:
            expand(source, probe, keep=True, expanded=True)
            result["coverage"] = [
                line.split("\t") for line in read(probe.with_suffix(".tsv")).splitlines()
            ]
            result["risks"] += [
                row
                for row in result["coverage"]
                if any(
                    s in row
                    for s in ("Unsupported", "Unstable", "GuardedWait", "NativeWait", "Restarted")
                )
            ]
        except (ValueError, ET.ParseError) as exc:
            result["risks"].append(str(exc))
    target.write_text(json.dumps(result, ensure_ascii=False, indent=2), "utf8")
    print(target)


def expand(
    source,
    target,
    dialogs=(),
    controls=(),
    verify=None,
    keep=False,
    expanded=False,
    banks_only=False,
    players=None,
):
    """Install both editable GUI definitions and matching runtime code atomically."""
    source = source.resolve()
    target = target.resolve()
    report = target.with_suffix(".tsv")
    if target.exists() or report.exists() or source == target or source in target.parents:
        raise ValueError("Choose a new sibling output and report name.")
    if not (source / "Triggers").is_file() or not (source / "MapScript.galaxy").is_file():
        raise ValueError("Save a clean SC2Components map with the GUI load_UMS action first.")
    if any(p.is_symlink() for p in source.rglob("*")):
        raise ValueError("Use a folder without symbolic links.")
    code = read(source / "MapScript.galaxy")
    root = ET.parse(
        source / "Triggers", parser=ET.XMLParser(target=ET.TreeBuilder(insert_comments=True))
    ).getroot()
    ids = [
        e.get("Id")
        for e in root.findall("Element")
        if e.find("FunctionDef[@Library='A55E0401'][@Id='40E86460']") is not None
    ]
    actions = [
        (e, a)
        for e in root.findall("Element[@Type='Trigger']")
        for a in e.findall("Action")
        if a.get("Id") in ids
    ]
    init = r"^[ \t]*libA55E0401_gf_LoadUMS\s*\([^;\n]*\);"
    if len(actions) != 1 or len(re.findall(init, clean(code), re.MULTILINE)) != 1:
        raise ValueError(
            "Expected one direct GUI load_UMS action in a map trigger. Save and export again."
        )
    if any(e.get("Id") in ("AB170000", "AB170001") for e in root.iter()):
        raise ValueError("Adapter already present or ID collision.")
    match = re.search(init, clean(code), re.MULTILINE)
    call_text = code[match.start() : match.end()]
    map_literal = re.search(r'LoadUMS\s*\(\s*"([a-zA-Z0-9_]{1,48})"\s*,', call_text)
    if not map_literal:
        raise ValueError("Set a literal map ID in load_UMS so the editor can preload both files.")
    map_id = map_literal[1]
    trigger, load = actions[0]
    call = root.find(f"Element[@Type='FunctionCall'][@Id='{load.get('Id')}']")
    param = call.find("Parameter")
    if (
        param is None
        or root.findtext(f"Element[@Type='Param'][@Id='{param.get('Id')}']/Value") != map_id
    ):
        raise ValueError(
            "GUI map ID differs from MapScript. Save the original in the editor again."
        )
    slots = player_slots(source, players)
    literal_preloads(root, trigger, load, map_id, slots)
    bank_review = (
        "MapBanks\t"
        + map_id
        + "\t"
        + " ".join(bank_names(map_id))
        + "\nHumanSlots\t"
        + ",".join(map(str, slots))
        + "\tMap bank preloads\n"
    )
    if banks_only:
        write_copy(source, target, root, code, map_id, bank_review, False, slots=slots)
        return
    locals_ = (
        {
            path.relative_to(source): text
            for path, text in local_sources(source)[0].items()
            if path.name.lower() != "mapscript.galaxy"
        }
        if expanded
        else {}
    )
    if keep:
        code = retain(root, code)
    # Only instrument native calls present in editable map-level custom code.
    code, films = local_films(root, code)
    cinema = False
    for e in root.findall("Element/ScriptCode"):
        before = e.text or ""
        after = instrument(before)
        if before != after:
            cinema = True
            e.text = after
    if cinema:
        # Instrument the map portion, never dependency implementations.
        split = max(
            0,
            code.rfind(
                "// Global Structures", 0, re.search(init, clean(code), re.MULTILINE).start()
            ),
        )
        code = code[:split] + instrument(code[split:])
    cinema = (
        cinema
        or any(instrument(v) != v for v in locals_.values())
        or bool(films)
        or (
            expanded
            and bool(
                re.search(r"\bWaitForCutsceneToEnd\((?:CutsceneLastCreated\(\)|gv_)", clean(code))
            )
        )
    )
    lifecycle = Lifecycle() if expanded else None
    adapter, review = generate(
        code + "\n" + "\n".join(locals_.values()),
        dialogs,
        controls,
        read(verify) if verify else None,
        cinema,
        expanded,
        named_variables(source, root),
        lifecycle,
    )
    if films:
        adapter = adapter.replace(CINEMA, film_source(True))
        review += f"TrackedPlayback\tCampaign\t{films} calls\n"
    runtime = ""
    events = ""
    if expanded:
        marker_source, markers = objective_pings(code, lifecycle)
        adapter = marker_source + adapter
        for path in markers:
            review += f"PersistentMarker\tPing\t{path}\tManaged objective pointer\n"
        code, clocks, clock_report = bind_attack_clocks(root, code)
        review += clock_report
        lifecycle.install.append("UMS_SetRestoreMode(2);")
        lifecycle.bind(17, "UMSX_Repaint")
        lifecycle.bind(18, "UMSX_Prepare")
        lifecycle.capture.extend(["UMSX_SavePresentation();", "UMSX_SaveCoverage();"])
        if clocks:
            adapter = clocks + adapter
            lifecycle.install.append("UMSA_InstallClocks();")
        code, events, event_report = bind_events(root, code)
        review += event_report
        if events:
            lifecycle.capture.append("UMSE_IO(true);")
            lifecycle.restore.append("UMSE_IO(false);")
        code, runtime, wait_report = expand_waits(root, code, cinema, "\n".join(locals_.values()))
        review += wait_report
        runtime, adapter, ai_calls = ai_workers(runtime, adapter)
        if ai_calls:
            review += f"AIWorkerCalls\t{ai_calls}\tObserved startup and rate settings\n"
        if runtime:
            lifecycle.continuations.append("UMSW_Install();")
        before_workers = code
        code, runtime, repaint, visual_report = visual_bindings(root, code, runtime, cinema)
        code, conditions = rewrite_conditions(root, code)
        review += f"PlacedConditions\t{conditions}\tRebound unit references\n"
        code, gates = gate_events(root, code)
        review += visual_report + f"PauseGuards\t{gates}\tMap event entry points\n"
        adapter = repaint + "\n" + adapter
        adapter, rewind_report = rewind_handlers(
            before_workers + "\n" + runtime, adapter, lifecycle
        )
        review += rewind_report
        # Apply the lifecycle template only to the generated portion of the adapter.
        adapter = lifecycle.render(adapter)
        # Automatic hooks also run on backup and rollback. Authored callbacks stay isolated.
        for event, idx in [("BeforeSave", 16), ("WorldRestored", 19), ("Loaded", 20)]:
            adapter = adapter.replace("UMS_On" + event + "(", f"UMSX_Bind({idx},")
            runtime = runtime.replace("UMS_On" + event + "(", f"UMSX_Bind({idx},")
    trigger, load = actions[0]
    trigger.insert(
        list(trigger).index(load) + 1, ET.Element("Action", Type="FunctionCall", Id="AB170001")
    )
    root.find("Root").insert(0, ET.Element("Item", Type="CustomScript", Id="AB170000"))
    script = ET.SubElement(root, "Element", Type="CustomScript", Id="AB170000")
    if "void UMSW_Track(" in runtime:
        adapter = re.sub(
            r"(void UMS_AutoRefresh\(\) \{\n(?:    (?:int|string) \w+;\n|\n)*)",
            r"\1    uwButtonCount=0;\n",
            adapter,
        )
        adapter = re.sub(
            r"UMS_RegisterControl\(k,([^\n;]+)\);",
            r"UMS_RegisterControl(k,\1); UMSW_Track(k,\1);",
            adapter,
        )
    if expanded:
        # Keep the loader's own full-screen controls outside map observation.
        if cinema:
            original_film = film_source(films)
            adapter = observed_calls(adapter).replace(observed_calls(original_film), original_film)
        else:
            adapter = observed_calls(adapter)
        for elem in root.findall("Element/ScriptCode"):
            if elem.text:
                elem.text = observed_calls(elem.text)
        # Exclude embedded libraries, including UMS itself, from call rewriting.
        start = code.find("// Global Structures", max(0, code.find("void libA55E0401_InitLib (")))
        if start < 0:
            start = max(0, code.find("trigger gt_"))
        tail = code[start:]
        import collections

        for fn, n in sorted(
            collections.Counter(m[1] for m in OBS_CALL.finditer(clean(tail))).items()
        ):
            review += f"ObservedCall\t{n}\t{fn}\n"
        code = code[:start] + observed_calls(tail)
    if events:
        runtime = events + runtime
    if runtime:
        # Keep cinematic helpers before the workers that reference them.
        film = film_source(films) if cinema else ""
        gui = film + "\n" + runtime + "\n" + adapter.replace(film, "")
        at = re.search(r"^bool gt_\w+_Func\s*\([^;\n]*\)\s*\{", code, re.MULTILINE).start()
        code = code[:at] + runtime + "\n" + code[at:]
    else:
        gui = adapter
    ET.SubElement(script, "ScriptCode").text = block(gui)
    call = ET.SubElement(root, "Element", Type="FunctionCall", Id="AB170001")
    ET.SubElement(call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
    ET.SubElement(call, "ScriptCode").text = block("UMS_BindScenario();")
    mark = re.search(init, clean(code), re.MULTILINE).end()
    code = code[:mark] + "\n    UMS_BindScenario();" + code[mark:]
    starts = list(re.finditer(r"^\w+\s+\w+\s*\([^;\n]*\)\s*\{", clean(code[:mark]), re.MULTILINE))
    if not starts:
        raise ValueError("Cannot find the initialization function.")
    at = starts[-1].start()
    if cinema:
        adapter = adapter.replace(film_source(films), "")
        code = code[:at] + adapter + code[at:]
        # An embedded UMS library must be declared before its consumers.
        library_end = code.find("void libA55E0401_InitLib (")
        at = next(m.start() for m in starts if m.start() > library_end)
        adapter = film_source(films)
    code = code[:at] + adapter + "\n" + code[at:]
    if expanded or films:
        review += f"Cleanup\tDetached GUI nodes\t{prune_actions(root)}\n"
    for path in locals_:
        review += f"LocalScript\t{path.as_posix()}\tRead and instrument local calls\n"
    write_copy(source, target, root, code, map_id, bank_review + review, True, locals_, slots)


def write_copy(
    source, target, root, code, map_id, review, has_adapter, local_files=None, slots=PLAYER_SLOTS
):
    """Publish the components folder only after all XML and scripts were written."""
    report = target.with_suffix(".tsv")
    target.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as temp:
        out = Path(temp) / target.name
        shutil.copytree(source, out)
        for relative, original in (local_files or {}).items():
            changed = observed_calls(instrument(original))
            if changed != original:
                (out / relative).write_text(changed, "utf8")
        # Standalone installation. Preserve every bank owned by the map itself.
        banks = out / "BankList.xml"
        bank_root = ET.parse(banks).getroot() if banks.exists() else ET.Element("BankList")
        register_banks(bank_root, map_id, slots)
        ET.indent(bank_root, space="    ")
        ET.ElementTree(bank_root).write(banks, encoding="utf-8", xml_declaration=True)
        ET.indent(root, space="    ")
        ET.ElementTree(root).write(out / "Triggers", encoding="utf-8", xml_declaration=True)
        (out / "MapScript.galaxy").write_text(code, "utf8")
        for loc in out.glob("*.SC2Data/LocalizedData/TriggerStrings.txt"):
            with loc.open("a", encoding="utf8") as f:
                if root.find("Element[@Type='FunctionDef'][@Id='AB220000']") is not None:
                    f.write(
                        "\nFunctionDef/Name/AB220000=UMS - Preload map banks\nFunctionDef/Grammar/AB220000=Preload banks for "
                        + map_id
                        + "\n"
                    )
                if has_adapter:
                    f.write("CustomScript/Name/AB170000=UMS - Automatic bindings\n")
        out.rename(target)
    report.write_text(review, "utf-8-sig")
    print(target, report, sep="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path, nargs="?")
    parser.add_argument("--dialog", action="append", type=symbol, default=[])
    parser.add_argument("--control", action="append", type=symbol, default=[])
    parser.add_argument("--verify-export", type=Path)
    parser.add_argument(
        "--retain-ui",
        action="store_true",
        help="Hide standard GUI dialogs instead of destroying them",
    )
    parser.add_argument(
        "--players",
        type=lambda s: [int(x) for x in s.split(",")],
        help="Override human slot IDs, for example 1,3,4",
    )
    parser.add_argument(
        "--dependency",
        type=Path,
        action="append",
        default=[],
        help="Read declarations from a dependency folder during analysis",
    )
    parser.add_argument(
        "--analyze",
        action="store_true",
        help="Write a read-only JSON coverage report beside the components folder",
    )
    parser.add_argument(
        "--expanded",
        action="store_true",
        help="Compile supported trigger waits into resumable actions",
    )
    parser.add_argument(
        "--banks-only",
        action="store_true",
        help="Install just the literal bank preloads for this map ID",
    )
    args = parser.parse_args()
    if args.dependency and (not args.analyze or not all(p.is_dir() for p in args.dependency)):
        parser.error("--dependency expects an existing directory and --analyze")
    if args.banks_only and (
        args.source.suffix.lower() == ".galaxy"
        or args.expanded
        or args.retain_ui
        or args.verify_export
        or args.dialog
        or args.control
    ):
        parser.error("--banks-only requires a components folder without scenario options")
    try:
        if args.analyze:
            analyze(args.source, args.destination, args.dependency)
        elif args.source.suffix.lower() == ".galaxy":
            if args.retain_ui or args.expanded:
                parser.error("Expanded and UI retention require components")
            bind(
                args.source,
                args.destination or args.source.with_name("Scenario.galaxy"),
                args.dialog,
                args.control,
                args.verify_export,
            )
        else:
            expand(
                args.source,
                args.destination or args.source.with_name(args.source.stem + "_UMS.SC2Map"),
                args.dialog,
                args.control,
                args.verify_export,
                args.retain_ui,
                args.expanded,
                args.banks_only,
                args.players,
            )
    except (OSError, ValueError, ET.ParseError) as error:
        parser.error(str(error))
