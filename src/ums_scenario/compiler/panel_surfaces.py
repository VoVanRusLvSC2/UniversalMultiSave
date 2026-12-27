"""Identify XML panels with a closed set of map-owned presentation effects."""
from pathlib import Path
import re
from xml.etree import ElementTree as ET

from ..frontend.recovery_ast import index


def explicit_visibility(folder, path):
    """Accept only a unique, directly authored Visible value in the entry layout.

    Never open arbitrary paths supplied by the map. A nested import, binding,
    template on the leaf or a competing frame definition needs a wider proof.
    """
    if not folder or not re.fullmatch(r'"[\w/ -]+"', path):
        return None
    base = Path(folder) / "Base.SC2Data"
    target = "GameUI/" + path[1:-1]
    matches = []

    def layout(name):
        source = (base / name).resolve()
        if not source.is_relative_to(base.resolve()) or source.stat().st_size > 16_777_216:
            raise ValueError("Non-local or oversized layout")
        doc = ET.parse(source).getroot()
        if doc.tag != "Desc":
            raise ValueError("Unexpected layout root")
        return doc

    def visit(node, prefix, game):
        for frame in node.findall("Frame"):
            name = prefix + frame.get("name", "")
            origin = frame.get("file", game)
            if name.casefold() == target.casefold():
                if (name != target or origin != "GameUI" or frame.get("type") != "Frame"
                        or frame.get("template") or len(frame.findall("Visible")) != 1):
                    raise ValueError("Ambiguous XML frame")
                prop = frame.find("Visible")
                if set(prop.attrib) != {"val"} or len(prop):
                    raise ValueError("Dynamic visibility")
                matches.append({"true": 1, "false": 0}[prop.get("val").lower()])
            visit(frame, name + "/", origin)

    try:
        desc = layout("UI/Layout/DescIndex.SC2Layout")
        for item in desc:
            name = item.get("path", "").replace("\\", "/")
            if (item.tag != "Include" or set(item.attrib) != {"path"}
                    or not re.fullmatch(r"UI/Layout/[\w/ .-]+\.SC2Layout", name, re.I)):
                return None
            doc = layout(name)
            if doc.find(".//Include") is not None or doc.find(".//Animation") is not None:
                return None
            visit(doc, "", "")
    except (OSError, KeyError, ValueError, ET.ParseError, RecursionError):
        return None
    return matches[0] if len(matches) == 1 else None


def bind(source, routes, folder, report, startup, permanent, includes, positioned):
    from .active_captions import dispatched

    tree = index(source)
    plans = {}
    if tree["errors"] or not tree.get("panelSurfaces"):
        return plans
    if includes.intersection({"DialogControlSetVisible", "DialogControlFadeTransparency",
                              "DialogControlSetPosition", "DialogControlHookupStandard",
                              "DialogControlLastCreated", "DialogControlDestroyAll",
                              "DialogDestroyAll", "PlayerGroupAll", "TriggerExecute"}):
        return plans
    once = dispatched(tree, startup, permanent, includes)
    rules = dict(routes)
    for field, path, mode, owner, visible, fades in tree["panelSurfaces"]:
        if owner in includes or field.split(".")[0] in includes:
            continue
        if rules.get(field) != [[[], "c_triggerControlTypePanel", path]]:
            continue
        claim = f"Partial\tControl\t{field}\tStock layout with 1 binding rules."
        found = [i for i, row in enumerate(report) if row.startswith(claim)]
        if len(found) != 1:
            continue
        if mode == "seeded" and owner in once:
            initial = -1
            positioned.add(field)
            properties = "visibility, placement and fade timeline"
        elif mode == "layout" and not fades:
            initial = explicit_visibility(folder, path)
            if initial is None:
                continue
            properties = "visibility including XML default"
        else:
            continue
        plans[field] = (path, initial)
        report[found[0]] = (f"Supported\tControl\t{field}\tAuthored panel {properties}. "
                            "Single hookup, path, type, per-seat journal and replay checks.")
        report.append(f"PanelSurface50\tControl\t{field}\t{path}\t{initial}\t{owner}\t{visible}\t{fades}")
    return plans


def runtime(lines):
    from ..templates import galaxy

    for marker, template in (("bool UMSF49_StockState(", "StartupPosition48"),
                             ("bool UMSF49_FadeMatches(", "GraphControl49")):
        if not any(marker in line for line in lines):
            lines.append(galaxy(template))
    lines.append(galaxy("PanelSurface50"))
