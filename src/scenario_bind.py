"""Prepare an editable map copy, or inspect its checkpoint coverage."""

import argparse
import re
import shutil
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

from ums_scenario.analysis import vision
from ums_scenario.analysis.actions import observer_sites
from ums_scenario.analysis.dependencies import dependency_scope, effect_report, library_cinema
from ums_scenario.analysis.call_graph import describe, functions, suspending
from ums_scenario.analysis.globals import after_scripts, scan_scripts
from ums_scenario.analysis.ownership import trigger_ids
from ums_scenario.analysis.records import pin_fields
from ums_scenario.compiler.custom import gate_callbacks
from ums_scenario.compiler.frames import CAPACITY
from ums_scenario.events import ai_workers, bind_attack_clocks, bind_events
from ums_scenario.fields import generate, named_variables, window_templates
from ums_scenario.films import CINEMA, film_source, instrument, local_films
from ums_scenario.presentation import (
    gate_events,
    observe_actions,
    observed_adapter,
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
    "shape",
    "wait_worker",
    "window_templates",
]
PLAYER_SLOTS = range(1, 16)


def player_slots(source, override=None):
    """Read the User rows from the v32, v34 or v39 MapInfo stream, leaving the map untouched."""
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
        version = int.from_bytes(data[4:8], "little")
        if data[:4] != b"IpaM" or version not in (32,34,39):
            raise ValueError("Unsupported MapInfo version.")
        for _ in range(2):
            mode = u32()
            if mode > 2:
                raise ValueError("Invalid MapInfo mode.")
            if mode == 2:
                string()
        string()
        if version==39:
            string()
        take(8)
        string()
        string()
        take(24)
        string()
        short()
        take(24)
        if version in (32,34):
            take(29)
        else:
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
        raise ValueError(
            "Choose a literal map ID of 1–48 letters, digits or underscores."
        )
    base = "UMS12" + map_id.replace("0", "00").replace("_", "0X")
    return tuple(base + side + part for part in ("", *map(str, range(1, 32))) for side in "AB")


def register_banks(root, map_id, slots=PLAYER_SLOTS):
    """Replace only UMS-owned preloads. Preserve campaign-specific banks."""
    names = bank_names(map_id)
    for entry in list(root.findall("Bank")):
        if entry.get("Name") in (
            *names,
            *("UMS" + n[5:] for n in names),
            "UniversalMultiSave",
            "UniversalMultiSaveB",
        ):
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
        if (
            call is None
            or call.find("FunctionDef[@Library='Ntve'][@Id='7D278C76']") is None
        ):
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
            ET.SubElement(
                call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="7D278C76"
            )
            for key, kind, value in [
                ("437A2BAF", "string", name),
                ("6B3940B7", "int", str(slot)),
            ]:
                arg = add("Param")
                ET.SubElement(call, "Parameter", Type="Param", Id=arg.get("Id"))
                ET.SubElement(
                    arg, "ParameterDef", Type="ParamDef", Library="Ntve", Id=key
                )
                ET.SubElement(arg, "Value").text = value
                ET.SubElement(arg, "ValueType", Type=kind)
    call = add("FunctionCall")
    ET.SubElement(call, "FunctionDef", Type="FunctionDef", Id=helper)
    trigger.insert(
        list(trigger).index(load),
        ET.Element("Action", Type="FunctionCall", Id=call.get("Id")),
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

    # Local handles expire with the invocation. Hiding them would leak controls.
    locals_ = {v.get("Id") for owner in elements.values()
               if owner.get("Type") in ("Trigger","FunctionDef")
               for v in owner.findall("Variable[@Type='Variable']")}
    for name, old, new, first, group, visible in [
        ("Dialog", "F4B5BEE7", "72C1FB76", "CB9F19F9", "FF091149", "25A88BC6"),
        ("DialogControl", "6BA3F195", "E37ACA0E", "21F36F40", "0EAACCBD", "3A302059"),
    ]:
        count = 0
        local_count = 0
        cutscenes = 0
        for e in elements.values():
            fn = e.find(f"FunctionDef[@Library='Ntve'][@Id='{old}']")
            if fn is None:
                continue
            param = elements[e.find("Parameter").get("Id")]
            ref = param.find("Variable")
            if (param.find("Parameter[@Type='ParamDef']") is not None
                    or (ref is not None and ref.get("Id") in locals_ and not ref.get("Library"))):
                local_count += 1
                continue
            child=param.find("FunctionCall")
            if name=="DialogControl" and child is not None:
                call=elements.get(child.get("Id"))
                if call is not None and call.find("FunctionDef[@Library='Ntve'][@Id='E6F8D690']") is not None:
                    cutscenes+=1
            count += 1
            fn.set("Id", new)
            elements[e.find("Parameter").get("Id")].find("ParameterDef").set(
                "Id", first
            )
            for key in [group, visible]:
                arg = allocate("Param")
                ET.SubElement(e, "Parameter", Type="Param", Id=arg.get("Id"))
                ET.SubElement(
                    arg, "ParameterDef", Type="ParamDef", Library="Ntve", Id=key
                )
                if key == group:
                    call = allocate("FunctionCall")
                    ET.SubElement(
                        call,
                        "FunctionDef",
                        Type="FunctionDef",
                        Library="Ntve",
                        Id="00000192",
                    )
                    ET.SubElement(
                        arg, "FunctionCall", Type="FunctionCall", Id=call.get("Id")
                    )
                else:
                    ET.SubElement(arg, "Value").text = "false"
                    ET.SubElement(arg, "ValueType", Type="bool")
        if count or local_count or name+"Destroy" in code:
            from ums_scenario.compiler.retain import guard_retained
            libraries=[e.get("Id") for e in root.findall("Library") if e.get("Id")]
            code = guard_retained(code, name, count, local_count, cutscenes, libraries)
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
        # Resolve the dependency set before building ASTs. This pass also runs
        # on generated, deeply nested code when checking the output digest.
        from ums_scenario.parser.lexer import TOKEN
        previous = None
        for match in TOKEN.finditer(data):
            if match.lastgroup in ("space", "comment"):
                continue
            include = previous == "include" and match.lastgroup == "string"
            previous = match[0]
            if not include:
                continue
            raw = match[0][1:-1]
            name = raw.lower().replace("\\", "/")
            if not name.endswith(".galaxy"):
                name += ".galaxy"
            if name.endswith("liba55e0401.galaxy"):
                continue
            from posixpath import normpath
            base = path.parent.relative_to(source).as_posix().casefold()
            opts = (normpath(base+"/"+name), normpath(name),normpath("base.sc2data/"+name))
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


@dependency_scope
def coverage(source, dependencies=()):
    """Inventory local scripts and layout frames without modifying the input map."""
    import collections

    files, external = local_sources(source)
    result = {"externalIncludes": external, "files": {}, "layouts": {}, "risks": []}
    result["waitCapacity"] = CAPACITY
    result["libraryEffects"] = effect_report("\n".join(files.values())).splitlines()
    result["functions"] = describe(
        {path.relative_to(source).as_posix(): text for path, text in files.items()}
    )
    # Resolve declarations for review only. Never copy or instrument dependency code.
    result["externalDeclarations"] = {}
    for dependency in dependencies:
        for path in sorted(dependency.rglob("*.galaxy")):
            if not path.resolve().is_relative_to(dependency.resolve()):
                continue
            relative = path.relative_to(dependency).as_posix()
            names = re.findall(
                r"(?m)^[ \t]*(?:native\s+)?\w+\s+(\w+)\s*\([^;{}]*\)\s*[;{]",
                clean(read(path)),
            )
            result["externalDeclarations"][dependency.name + "/" + relative] = sorted(
                set(names)
            )
    result["guiCustomBlocks"] = 0
    if (source / "Triggers").is_file():
        root = ET.parse(source / "Triggers")
        result["guiCustomBlocks"] = len(root.findall("Element/ScriptCode"))
    for path, raw in files.items():
        if (
            path.name.lower() == "mapscript.galaxy"
            and "void libA55E0401_InitLib (" in raw
        ):
            pos = raw.find(
                "// Global Structures", raw.index("void libA55E0401_InitLib (")
            )
            if pos >= 0:
                raw = raw[pos:]
        code = clean(raw)
        funcs = {
            fn.name: {
                "calls": sorted({name for name, _ in fn.calls}),
                "waits": sum(name == "Wait" for name, _ in fn.waits),
                "suspensions": fn.waits,
            }
            for fn in functions(raw)
        }
        result["files"][path.relative_to(source).as_posix()] = {
            "functions": funcs,
            "globals": sorted(set(re.findall(r"\bgv_\w+", code))),
            "observedCalls": dict(
                collections.Counter(name for _,_,name in observer_sites(raw))
            ),
            "aiCalls": sorted(
                set(re.findall(r"\b(?:AI|lib\w+_gf_AI)\w+(?=\s*\()", code))
            ),
            "bindings": [
                raw[m.start() : m.end()].strip()
                for m in re.finditer(
                    r"\bDialogControl(?:Hookup\w*|CreateFromTemplate)\s*\([^;\n]*\)",
                    code,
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


def analyze(source, destination=None, dependencies=(), verify=None, audit_all=False):
    """Run the actual conversion in an isolated folder and retain only JSON."""
    import json

    source = source.resolve()
    target = (destination or source.with_suffix(".analysis.json")).resolve()
    if source in target.parents or target.exists():
        raise ValueError("Choose a new report outside the source map.")
    if any(p.is_symlink() for p in source.rglob("*")):
        raise ValueError("Symbolic links are not supported.")
    result = coverage(source, dependencies)
    if audit_all:
        from ums_scenario.catalog.capabilities import audit
        files,_ = local_sources(source)
        from ums_scenario.frontend.recovery_ast import analyze_project
        project = {p.relative_to(source).as_posix():s for p,s in files.items()}
        for number, root in enumerate(dependencies):
            for path in sorted(root.rglob("*")):
                if (path.is_file() and path.suffix.lower()==".galaxy"
                        and path.resolve().is_relative_to(root.resolve())):
                    name = path.relative_to(root).as_posix()
                    project[f"@dependency/{number}/{name}"] = read(path)
        from ums_scenario.analysis.state_effects import dependency_graph
        from ums_scenario.analysis.data_classes import gui_catalog, native_classes
        result["dataClasses"] = {"galaxy":native_classes(), "editor":gui_catalog()}
        result["syntaxTrees"] = analyze_project(project)
        result["audit"] = audit({p.relative_to(source).as_posix():s for p,s in files.items()})
        result["stateDependencies"] = dependency_graph(project, result["syntaxTrees"], result["audit"]["catalog"])
    with tempfile.TemporaryDirectory(dir=target.parent) as temp:
        probe = Path(temp) / "Check.SC2Map"
        try:
            build_input = source
            if audit_all and "load_UMS(" not in read(source/"MapScript.galaxy"):
                import shutil
                from ums_scenario.installation import add_start, default_id
                build_input = Path(temp)/"Author.SC2Map"
                shutil.copytree(source,build_input)
                add_start(build_input,default_id(source),"Analysis")
            expand(build_input, probe, keep=True, expanded=True, verify=verify,dependencies=dependencies)
            result["coverage"] = [
                line.split("\t")
                for line in read(probe.with_suffix(".tsv")).splitlines()
            ]
            result["risks"] += [
                row
                for row in result["coverage"]
                if any(
                    s in row
                    for s in (
                        "Unsupported",
                        "Unstable",
                        "AdapterBypass",
                        "TypeAuditIncomplete",
                        "ExternalSkipped",
                        "RegionFrame",
                        "GuardedWait",
                        "NativeWait",
                        "LibraryWait",
                        "Blocked",
                    )
                )
            ]
        except (ValueError, ET.ParseError) as exc:
            result["risks"].append(str(exc))
    target.write_text(json.dumps(result, ensure_ascii=False, indent=2), "utf8")
    print(target)


@dependency_scope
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
    strict=False,
    dependencies=(),
    revision=None,
    *,
    _startup_tree=None,
):
    """Install both editable GUI definitions and matching runtime code atomically."""
    source = source.resolve()
    target = target.resolve()
    report = target.with_suffix(".tsv")
    if (
        target.exists()
        or report.exists()
        or source == target
        or source in target.parents
    ):
        raise ValueError("Choose a new sibling output and report name.")
    if expanded and not (source/"Triggers").exists() and (source/"MapScript.galaxy").is_file():
        from ums_scenario.installation import add_start, default_id, link_mod

        if any(p.is_symlink() or getattr(p,"is_junction",lambda: False)() for p in source.rglob("*")):
            raise ValueError("Use a map without symbolic links or junctions.")
        target.parent.mkdir(parents=True,exist_ok=True)
        with tempfile.TemporaryDirectory(dir=target.parent) as work:
            folder=Path(work)/"Script.SC2Map"
            shutil.copytree(source,folder)
            title=re.sub(r"[^a-zA-Zа-яА-ЯёЁ0-9 ._()-]"," ",source.stem).strip()[:40]
            add_start(folder,default_id(source),title or default_id(source))
            link_mod(folder)
            return expand(folder,target,dialogs,controls,verify,keep,expanded,banks_only,players,strict)
    if (
        not (source / "Triggers").is_file()
        or not (source / "MapScript.galaxy").is_file()
    ):
        raise ValueError(
            "Save a clean SC2Components map with the GUI load_UMS action first."
        )
    if any(p.is_symlink() for p in source.rglob("*")):
        raise ValueError("Use a folder without symbolic links.")
    code = read(source / "MapScript.galaxy")
    # The wizard owns an isolated temporary source. Consume its fresh tree
    # once, then serialize only the final GUI after the binding pass.
    root = _startup_tree
    if root is None:
        root = ET.parse(
            source / "Triggers",
            parser=ET.XMLParser(target=ET.TreeBuilder(insert_comments=True)),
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
        raise ValueError(
            "Set a literal map ID in load_UMS so the editor can preload both files."
        )
    map_id = map_literal[1]
    trigger, load = actions[0]
    call = root.find(f"Element[@Type='FunctionCall'][@Id='{load.get('Id')}']")
    param = call.find("Parameter")
    if (
        param is None
        or root.findtext(f"Element[@Type='Param'][@Id='{param.get('Id')}']/Value")
        != map_id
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
    if expanded and locals_:
        init_hooks = {
            node.text.strip() for node in root.findall("Element[@Type='CustomScript']/InitFunc")
            if node.text and node.text.strip()
        }
        if init_hooks:
            local_functions=[fn for text in locals_.values() for fn in functions(text)]
            unsafe_init=init_hooks & suspending([*functions(code),*local_functions])
            if unsafe_init:
                raise ValueError("Unowned script initializer can suspend: "+", ".join(sorted(unsafe_init)))
    from ums_scenario.source import campaign_includes
    external_libs = campaign_includes(root, code) if expanded else {}
    audit_sources = {"MapScript.galaxy":code, **{p.as_posix():v for p,v in locals_.items()}} if expanded else {}
    if expanded:
        from ums_scenario.analysis.overwritten_controls import retain_controls
        from ums_scenario.analysis.scroll_labels import publish_scroll_labels
        # Audit author locations against the input. Frame classification also
        # needs the generated scrolling label declarations before retention.
        scroll_labels = {}
        published = publish_scroll_labels(code, tuple(locals_.values()), scroll_labels)
        frame_sources = (published, *locals_.values())
        code = retain_controls(locals_, published)
    scripts = None
    if expanded:
        from ums_scenario.frontend.tree_cache import project
        settings = dict(keep=keep, expanded=expanded, strict=strict, players=players, banks_only=banks_only)
        with project({"<export>": code, **locals_}, settings, dependencies):
            scripts = scan_scripts(root, code, locals_, source, dependencies)
            scripts.scroll_labels.update(scroll_labels)
    if keep:
        code = retain(root, code)
    # Only instrument native calls present in editable map-level custom code.
    library_report=""
    if expanded:
        observed_source=code+"\n"+"\n".join(locals_.values())
        from ums_scenario.frontend.recovery_ast import index as syntax_index
        from ums_scenario.compiler.regions import region_diagnostics, startup_event_diagnostics
        from ums_scenario.analysis.widget_lifetime import helper_diagnostics
        for path, text in audit_sources.items():
            tree = syntax_index(text)
            library_report += helper_diagnostics(path,text,tree,scripts.anonymous_widgets.values())
            library_report += region_diagnostics(path,text,tree,scripts.region_ids,scripts.region_names)
            library_report += startup_event_diagnostics(path,text,tree)
            for site in tree["triggers"]:
                if site["name"] == "TriggerCreate" and site["callback"] is None:
                    library_report += f"DynamicCallback\t{path}\tline {site['line']}\tRuntime target unknown\n"
            if tree["errors"]:
                library_report += f"RecoveryPartial\t{path}\t{tree['errors'][0]}\n"
            else:
                library_report += f"RecoveryAST\t{path}\t{len(tree['functions'])} functions, {len(tree['calls'])} calls\n"
        from ums_scenario.analysis.data_classes import data_inventory
        library_report+=data_inventory(audit_sources)
        library_report+=effect_report(observed_source)
        from ums_scenario.analysis.actions import action_report
        library_report+=action_report(observed_source)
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
                "// Global Structures",
                0,
                re.search(init, clean(code), re.MULTILINE).start(),
            ),
        )
        code = code[:split] + instrument(code[split:])
    cinema = (
        cinema
        or any(instrument(v) != v for v in locals_.values())
        or bool(films)
        or (expanded and library_cinema(observed_source))
        or (
            expanded
            and bool(
                re.search(
                    r"\bWaitForCutsceneToEnd\((?:CutsceneLastCreated\(\)|CutsceneGetTriggerControl\(|gv_)",
                    clean(code),
                )
            )
        )
    )
    lifecycle = Lifecycle() if expanded else None
    original = code + "\n" + "\n".join(locals_.values())
    reference = read(verify) if verify else None
    pins = {}
    owners = {}
    runtime = events = ""
    if expanded:
        pins = pin_fields(root, code, reference)
        if reference is None:
            from ums_scenario.analysis.records import global_ids
            variables, trigger_names = global_ids(source, root, code, revision)
            pins.update(variables)
            pins.update(trigger_ids(root, original, trigger_names, revision))
        recipes = vision.regions(original)
        if recipes and any(kind=="revealer" and path not in recipes for path,kind,_ in fields(original)):
            # One dynamic owner requires a shared registry across all aliases.
            recipes = {}
        marker_origin = code
        marker_source, markers = objective_pings(marker_origin, lifecycle)
        from ums_scenario.rewind import marker_preflight
        marker_source += marker_preflight(markers, lifecycle)
        clock_keys={}
        code, clocks, clock_report = bind_attack_clocks(root, code, clock_keys=clock_keys)
        if not clocks and root.find("Element[@Type='CustomScript']/InitFunc[.='umsSourceInit']") is not None:
            for path, script in locals_.items():
                if path.name.casefold() == "umsmapsource.galaxy":
                    locals_[path], clocks, summary = bind_attack_clocks(root, script, script_entry="umsSourceInit",clock_keys=clock_keys)
                    clock_report += summary
                    break
        code, events, event_report = bind_events(root, code)
        from ums_scenario.compiler.regions import placed_regions
        from ums_scenario.compiler.models import cleanup_factories
        cleanup_factories(locals_, scripts)
        from ums_scenario.compiler.lifetimes import timed_factories
        from ums_scenario.analysis.frame_controls import FrameControls
        frame_controls = FrameControls.from_sources(frame_sources)
        with timed_factories(original, scripts.timed_effects):
            code, runtime, wait_report = expand_waits(
                root, code, cinema, local_files=locals_, regions=placed_regions(source), screen_callbacks=scripts.screen_callbacks,
                doodads=scripts.identities.get("doodad",()), worker_triggers=scripts.worker_triggers,
                startup_regions=scripts.startup_regions, markers=markers, staged_bindings=scripts.staged_bindings,
                library_loops=scripts.library_loops, control_locals=scripts.control_locals,
                frame_controls=frame_controls, wait_control_sites=scripts.wait_control_sites,
                scroll_labels=scripts.scroll_labels,
                shape_inputs=scripts.shape_inputs
            )
        code, script_guards = gate_callbacks(root, code, locals_, scripts.handles)
        wait_report += "".join(entry + "\n" for entry in script_guards)
        has_workers = bool(runtime)
        before_workers = code
        from ums_scenario.rewind import worker_ping_drops
        runtime = worker_ping_drops(runtime, markers)
        code, runtime, repaint, visual_report = visual_bindings(
            root, code, runtime, cinema, bool(recipes), scripts.identities.get("doodad", ())
        )
        from ums_scenario.analysis.ui_factory import worker_images
        runtime, image_recipes = worker_images(runtime, "\n".join([code, *locals_.values()]))
        from ums_scenario.analysis.actor_owners import observe_actors
        runtime=observe_actors(locals_,runtime,scripts)
        from ums_scenario.analysis.actor_owners import observe_map_actors
        code,runtime=observe_map_actors(locals_,code,runtime,original,scripts)
        from ums_scenario.analysis.vision_registry import observe_map
        if not recipes:
            code, runtime, owners = observe_map(
                locals_, runtime, code, scripts, placed_regions(source), lifecycle, original=original
            )
        from ums_scenario.analysis.doodad_actions import project as project_doodads
        code,runtime,doodad_report=project_doodads(code,runtime,scripts.identities.get("doodad",()),lifecycle,source)
        visual_report+=doodad_report
        from ums_scenario.analysis.actor_batches import observe_batches
        runtime, batch_owners = observe_batches(locals_,runtime,code,scripts,lifecycle)
        owners.update(batch_owners)
        from ums_scenario.templates import galaxy as galaxy_module
        for position, field in enumerate(sorted(scripts.private_phases)):
            if any(field in text for text in locals_.values()):
                continue
            phase="umsConfig47_"+str(position)
            runtime+="\n"+galaxy_module("PrivatePhase").replace("@id",phase).replace("@var",field)
            lifecycle.install.append(f"{phase}Base={field};")
            lifecycle.bind(24,phase+"Check")
            lifecycle.capture.append(phase+"IO(true);")
            lifecycle.restore.append(phase+"IO(false);")
            owners[field]="Provider-local initialization. Only the phase is portable."
        transformed = "\n".join([code, runtime, *locals_.values()])
        helpers, legacy_owners = vision.emit(recipes, transformed, lifecycle)
        owners.update(legacy_owners)
        runtime = helpers + runtime
        from ums_scenario.compiler.circles import instrument as instrument_circles
        runtime = instrument_circles(original, runtime, scripts, clock_keys, locals_.values())
    if expanded:
        from ums_scenario.rewind import rewind_facts
        event_plan = rewind_facts(before_workers + "\n" + runtime, scripts.point_ids)
        _, retired, _, listeners = event_plan
        verified_units = set(map(str,scripts.unit_ids))
        scripts.placed_listeners = tuple(row for row in listeners
                                         if row[2] in verified_units and row[1] not in retired)
    from ums_scenario.compiler.displaced import Handoffs
    if expanded:
        from ums_scenario.compiler.marker_clocks import observe as observe_marker_clocks
        code,runtime=observe_marker_clocks(marker_origin,code,runtime,locals_,markers,scripts.marker_clocks)
        if scripts.marker_clocks:
            marker_source,markers=objective_pings(marker_origin,None,scripts.marker_clocks)
            marker_source+=marker_preflight(markers,None,scripts.marker_clocks)
        # Classify the executable recipe only after adding expiry clocks and
        # wait-frame identities. Earlier projections cannot see either one.
        owners.update(vision.presentation_owners(
            original, transformed, repaint, markers, marker_source, scripts.include_names,
            clocks=scripts.marker_clocks, workers=runtime))
        from ums_scenario.compiler.camera_bounds import observe as observe_camera_bounds
        code,runtime,scripts.camera_sites=observe_camera_bounds(code,runtime,locals_)
        from ums_scenario.compiler.key_inputs import observe as observe_key_inputs
        code,runtime=observe_key_inputs(original,code,runtime,locals_,scripts)
        from ums_scenario.compiler.named_inputs import observe as observe_named_inputs
        code,runtime=observe_named_inputs(original,code,runtime,locals_,scripts)
        from ums_scenario.compiler.region_observers import observe as observe_region_batches
        runtime = observe_region_batches(runtime, locals_, scripts)
    handoffs = Handoffs(code, runtime, locals_) if expanded else None
    adapter, review = generate(
        original,
        dialogs,
        controls,
        reference,
        cinema,
        expanded,
        named_variables(source, root),
        lifecycle,
        pins,
        owners,
        scripts,
        transformed=transformed if expanded else None,
        data_folder=source,
        image_recipes=image_recipes if expanded else None,
        clock_keys=clock_keys if expanded else None,
        index_controls="void UMSW_Track(" in runtime,
        revision=revision,
        handoffs=handoffs,
    )
    if handoffs is not None:
        code = handoffs.apply()
        from ums_scenario.compiler.frames import bind_scroll_checks
        runtime = bind_scroll_checks(handoffs.workers(), wait_report, review)
    if films:
        adapter = adapter.replace(CINEMA, film_source(True))
        review += f"TrackedPlayback\tCampaign\t{films} calls\n"
    if expanded:
        adapter = marker_source + adapter
        for path in markers:
            review += f"PersistentMarker\tPing\t{path}\tManaged objective pointer\n"
        for path,spec in sorted(scripts.marker_clocks.items()):
            number,span=spec[:2]
            if len(spec)==3:
                review += f"MarkerSeries50\tPing\t{path}\t{spec[2]}\n"
            review += f"MarkerClock50\tPing\t{path}\t{number}\t{span}\n"
        review += clock_report
        review += library_report
        lifecycle.install.append("UMS_SetRestoreMode(2);")
        lifecycle.bind(17, "UMSX_Repaint")
        if scripts.camera_sites:
            lifecycle.bind(18, "UMS49_CameraRestore")
            lifecycle.capture.append('if (!UMS49_CameraIO(true)) { DataTableSetString(true,"UMS.Block","Invalid camera bounds"); return false; }')
        # Named children must be re-created before the property journal runs.
        for row in wait_report.splitlines():
            if row.startswith("WindowRecipe49\t"):
                site = int(row.split("\t")[1])
                lifecycle.bind(18, f"UMSW49_PrepareWindow{site}")
        lifecycle.bind(18, "UMSX_Prepare")
        lifecycle.capture.extend(["UMSX_SavePresentation();", "UMSX_SaveCoverage();"])
        if clocks:
            if "timer UMSA_PrepareClock(" in clocks:
                # The initializer consumes the factory before the late binding script.
                cut = clocks.index("void UMSA_RunClock(")
                runtime = clocks[:cut] + runtime
                clocks = clocks[cut:]
            adapter = clocks + adapter
            lifecycle.install.append("UMSA_InstallClocks();")
        review += event_report
        if events:
            lifecycle.capture.append("UMSE_IO(true);")
            lifecycle.restore.append("UMSE_IO(false);")
        review += wait_report
        from ums_scenario.compiler.local_panels import rebind
        runtime = rebind(runtime,scripts.local_panels)
        runtime, adapter, ai_calls = ai_workers(runtime, adapter)
        if ai_calls:
            review += f"AIWorkerCalls\t{ai_calls}\tObserved startup and rate settings\n"
        if has_workers:
            lifecycle.continuations.append("UMSW_Install();")
        code, conditions = rewrite_conditions(root, code)
        review += f"PlacedConditions\t{conditions}\tRebound unit references\n"
        code, gates = gate_events(root, code)
        review += visual_report + f"PauseGuards\t{gates}\tMap event entry points\n"
        adapter = repaint + "\n" + adapter
        adapter, rewind_report = rewind_handlers(
            before_workers + "\n" + runtime, adapter, lifecycle, event_plan,
            scripts.required_listeners, scripts.session_modes
        )
        review += rewind_report
        # Apply the lifecycle template only to the generated portion of the adapter.
        adapter = lifecycle.render(adapter)
        from ums_scenario.frontend.recovery_ast import verify_worker
        verify_worker(adapter)
        # Automatic hooks also run on backup and rollback. Authored callbacks stay isolated.
        for event, idx in [("BeforeSave", 16), ("WorldRestored", 19), ("Loaded", 20)]:
            adapter = adapter.replace("UMS_On" + event + "(", f"UMSX_Bind({idx},")
            runtime = runtime.replace("UMS_On" + event + "(", f"UMSX_Bind({idx},")
    trigger, load = actions[0]
    trigger.insert(
        list(trigger).index(load) + 1,
        ET.Element("Action", Type="FunctionCall", Id="AB170001"),
    )
    tree = root.find("Root")
    from ums_scenario.compiler.dynamic import WATCH_ID

    position = int(len(tree) > 0 and tree[0].get("Id") == WATCH_ID)
    if "CustomWait\t" in review or (locals_ and "Blocked\t" in review):
        # The editor emits custom scripts in tree order. A converted callback's
        # include supplies its trigger handle and a forward worker declaration.
        for index, item in enumerate(tree):
            if item.get("Type") != "CustomScript":
                continue
            text = (
                root.findtext(
                    f"Element[@Type='CustomScript'][@Id='{item.get('Id')}']/ScriptCode"
                )
                or ""
            )
            if "bool UMSW_Run" in text or re.search(r'(?m)^\s*include\s+"', text):
                position = index + 1
    if scripts and scripts.rows:
        position = max(position,after_scripts(root,scripts.scripts))
    tree.insert(position, ET.Element("Item", Type="CustomScript", Id="AB170000"))
    script = ET.SubElement(root, "Element", Type="CustomScript", Id="AB170000")
    if expanded:
        # Keep the loader's own full-screen controls outside map observation.
        if cinema:
            original_film = film_source(films)
            adapter = observed_adapter(adapter).replace(
                observed_calls(original_film), original_film
            )
        else:
            adapter = observed_adapter(adapter)
        for elem in root.findall("Element/ScriptCode"):
            if elem.text:
                elem.text = observed_calls(elem.text)
        # Exclude embedded libraries, including UMS itself, from call rewriting.
        start = code.find(
            "// Global Structures", max(0, code.find("void libA55E0401_InitLib ("))
        )
        if start < 0:
            start = max(0, code.find("trigger gt_"))
        tail = code[start:]
        import collections

        for fn, n in sorted(
            collections.Counter(name for _,_,name in observer_sites(tail)).items()
        ):
            review += f"ObservedCall\t{n}\t{fn}\n"
        code = code[:start] + observed_calls(tail)
        from ums_scenario.analysis.actions import route_libraries
        code = route_libraries(root, code)
    if events:
        runtime = events + runtime
    if runtime:
        # Keep cinematic helpers before the workers that reference them.
        film = film_source(films) if cinema else ""
        gui = film + "\n" + runtime + "\n" + adapter.replace(film, "")
        at = re.search(
            r"^bool gt_\w+_Func\s*\([^;\n]*\)\s*\{", code, re.MULTILINE
        ).start()
        code = code[:at] + runtime + "\n" + code[at:]
    else:
        gui = adapter
    ET.SubElement(script, "ScriptCode").text = block(gui)
    call = ET.SubElement(root, "Element", Type="FunctionCall", Id="AB170001")
    ET.SubElement(
        call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123"
    )
    ET.SubElement(call, "ScriptCode").text = block("UMS_BindScenario();")
    mark = re.search(init, clean(code), re.MULTILINE).end()
    code = code[:mark] + "\n    UMS_BindScenario();" + code[mark:]
    starts = list(
        re.finditer(r"^\w+\s+\w+\s*\([^;\n]*\)\s*\{", clean(code[:mark]), re.MULTILINE)
    )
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
    review += (
        f"WaitCapacity\t{CAPACITY}\tConcurrent frames, independent of site count\n"
    )
    if external_libs:
        remaining = {elem.get("Library") for elem in root.iter()}
        lost = [key for key in external_libs if key not in remaining]
        if lost:
            headers = "".join(f'include "{external_libs[key]}"\n' for key in lost)
            starts = "".join(f"lib{key}_InitLib();\n" for key in lost)
            script.find("ScriptCode").text = block(headers + gui)
            call.find("ScriptCode").text = block(starts + "UMS_BindScenario();")
            review += f"WorkerLibraries\t{len(lost)}\t{', '.join(lost)}\n"
    if expanded:
        from ums_scenario.analysis.actions import route_xml
        route_xml(root)
        from ums_scenario.compiler.window_templates import close_releases
        code = close_releases(code, review)
        from ums_scenario.analysis.actions import call_audit
        emitted = {"MapScript.galaxy":code, **{p.as_posix():observed_calls(instrument(v)) for p,v in locals_.items()}}
        from ums_scenario.frontend.recovery_ast import check_binding_order
        review += check_binding_order(emitted)
        review += call_audit(audit_sources, emitted)
    if strict:
        blockers = [
            line
            for line in review.splitlines()
            if line.split("\t")[0]
            in {
                "Blocked",
                "AdapterBypass",
                "GuardedWait",
                "NativeWait",
                "LibraryWait",
                "Unstable",
                "Unsupported",
            }
        ]
        if blockers:
            raise ValueError(
                "Strict coverage rejected "
                + str(len(blockers))
                + " risks: "
                + " | ".join(blockers[:8])
            )
    for path in locals_:
        review += f"LocalScript\t{path.as_posix()}\tRead and instrument local calls\n"
    write_copy(
        source, target, root, code, map_id, bank_review + review, True, locals_, slots
    )


def write_copy(
    source,
    target,
    root,
    code,
    map_id,
    review,
    has_adapter,
    local_files=None,
    slots=PLAYER_SLOTS,
):
    """Publish the components folder only after all XML and scripts were written."""
    report = target.with_suffix(".tsv")
    target.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as temp:
        out = Path(temp) / target.name
        shutil.copytree(source, out)
        for relative, original in (local_files or {}).items():
            changed = observed_calls(instrument(original))
            if changed != read(out / relative):
                (out / relative).write_text(changed, "utf8")
        # Standalone installation. Preserve every bank owned by the map itself.
        banks = out / "BankList.xml"
        bank_root = (
            ET.parse(banks).getroot() if banks.exists() else ET.Element("BankList")
        )
        register_banks(bank_root, map_id, slots)
        ET.indent(bank_root, space="    ")
        ET.ElementTree(bank_root).write(banks, encoding="utf-8", xml_declaration=True)
        ET.indent(root, space="    ")
        ET.ElementTree(root).write(
            out / "Triggers", encoding="utf-8", xml_declaration=True
        )
        (out / "MapScript.galaxy").write_text(code, "utf8")
        for loc in out.glob("*.SC2Data/LocalizedData/TriggerStrings.txt"):
            with loc.open("a", encoding="utf8") as f:
                if (
                    root.find("Element[@Type='FunctionDef'][@Id='AB220000']")
                    is not None
                ):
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
        help="Read declarations and suspension effects from a dependency directory",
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
    parser.add_argument(
        "--strict",
        action="store_true",
        help="Reject unsupported Expanded state before creating an output map",
    )
    parser.add_argument("--audit-all", action="store_true", help="Include native signature evidence and per-call source locations")
    args = parser.parse_args()
    if args.audit_all and not args.analyze:
        parser.error("--audit-all requires --analyze")
    if args.strict and (not args.expanded or args.analyze or args.banks_only):
        parser.error("--strict requires --expanded on a components folder")
    if args.dependency and (
        not (args.analyze or args.expanded) or not all(p.is_dir() for p in args.dependency)
    ):
        parser.error("--dependency expects an existing directory with --analyze or --expanded")
    if args.banks_only and (
        args.source.suffix.lower() == ".galaxy"
        or args.expanded
        or args.retain_ui
        or args.verify_export
        or args.dialog
        or args.control
    ):
        parser.error(
            "--banks-only requires a components folder without scenario options"
        )
    try:
        if args.analyze:
            analyze(args.source, args.destination, args.dependency, args.verify_export, args.audit_all)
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
                args.destination
                or args.source.with_name(args.source.stem + "_UMS.SC2Map"),
                args.dialog,
                args.control,
                args.verify_export,
                args.retain_ui,
                args.expanded,
                args.banks_only,
                args.players,
                args.strict,
                dependencies=args.dependency,
            )
    except (OSError, ValueError, ET.ParseError) as error:
        parser.error(str(error))
