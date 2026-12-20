"""Redirect native GUI calls without changing arguments, evaluation order or owners."""

import re
import zlib

from ..source import clean

ACTION_IDS = {
    "DialogControlSetVisible": "E37ACA0E",
    "DialogControlSetEnabled": "CF9D5789",
    "DialogControlSetPosition": "A2C9BF0F",
    "DialogControlSetPositionRelative": "A36F87CD",
    "DialogControlSetFullDialog": "96B15E03",
    "DialogControlSetSize": "B71342F4",
    "PlayerSetSkin": "D3BCC3BA",
    "UISetMode": "8EDD3557",
    "UnitSetScale": "00000228",
    "UnitSetHeight": "5B98BEAA",
    "VisFillArea": "9A321718",
}
API = "A55E0401"


def adapter_id(name):
    """Match the stable IDs in the mod's hidden native function declarations."""
    return "%08X" % (
        zlib.crc32(("UMS:FunctionDefobserve30/" + name).encode()) & 0xFFFFFFFF
    )


def route_xml(root):
    """Keep the original Ntve parameter definitions, including anchors and presets."""
    by_id = {v: k for k, v in ACTION_IDS.items()}
    for owner in [root, *root.findall("Library")]:
        if owner.get("Id") == API:
            continue
        for ref in owner.findall(
            "./Element[@Type='FunctionCall']/FunctionDef[@Library='Ntve']"
        ):
            name = by_id.get(ref.get("Id"))
            if name:
                ref.set("Library", API)
                ref.set("Id", adapter_id(name))


def route_libraries(root, code):
    """Match only functions owned by an embedded map library, never UMS itself."""
    prefixes = tuple(
        "lib" + node.get("Id") + "_"
        for node in root.findall("Library")
        if node.get("Id") and node.get("Id") != API
    )
    if not prefixes:
        return code
    from .call_graph import functions

    def decorate(text):
        mask = clean(text)
        for hit in reversed(
            list(re.finditer(r"\b(?:" + "|".join(ACTION_IDS) + r")(?=\s*\()", mask))
        ):
            text = text[: hit.start()] + "UMSX_" + text[hit.start() :]
        return text

    for lib in root.findall("Library"):
        if lib.get("Id") != API:
            for node in lib.findall("Element/ScriptCode"):
                if node.text:
                    node.text = decorate(node.text)
    patches = []
    for fn in functions(code):
        if fn.name.startswith(prefixes):
            text = decorate(fn.body)
            if text != fn.body:
                patches.append((fn.body_start, fn.body_end, text))
    for start, end, text in reversed(patches):
        code = code[:start] + text + code[end:]
    return code


def action_report(source):
    """Count map sites before inserting control factories, adapters or replay code."""
    from collections import Counter

    from .call_graph import functions

    counts = Counter(
        name
        for fn in functions(source)
        if not fn.name.startswith(("UMS", "libA55E0401_", "ums_"))
        for name, _ in fn.calls
        if name in ACTION_IDS
    )
    return "".join(
        f"ActionSite\t{count}\t{name}\tSource sites before expansion\n"
        for name, count in sorted(counts.items())
    )
