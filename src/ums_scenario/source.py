"""Parse editor symbols, declarations and stable field paths."""

from .native import core

import argparse
import re

PATH = r"gv_\w+(?:\.\w+|\[[^\n;\]]*\])*"
TYPES = {
    "int": "Int",
    "fixed": "Real",
    "datetime": "Int",
    "string": "String",
    "bool": "Bool",
    "unit": "Unit",
    "unitgroup": "Group",
    "point": "Point",
    "soundlink": "SoundLink",
    "unitfilter": "Filter",
    "camerainfo": "CameraInfo",
    "byte": "Byte",
    "color": "Color",
    "text": "Text",
    "unitref": "Reference",
    "abilcmd": "Command",
    "order": "Order",
}
LIVE = {
    "marker": "MarkerState",
    "TimerWindow": "WindowState",
    "region": "RegionState",
    "Ping": "PingState",
}
PARTIAL = {
    "marker": "Existing marker caster and flags",
    "timer": "Pause state only. Use RegisterTimerEx for a known period.",
    "TimerWindow": "Visibility on an existing window",
    "region": "Placed region identity, offset and host. Dynamic identities are session-local. Shape edits are not rewound.",
    "Ping": "Readable properties on a live ping",
    "unitref": "Resolved target only",
    "order": "Command, player and directly readable targets",
    "Objective": "Existing objective state",
    "Dialog": "Existing window",
    "Control": "Existing control",
    "trigger": "Live registered trigger. Enabled state and logical run/evaluation counts. No reconstruction of destroyed handlers.",
    "revealer": "Keep current handle. Galaxy has no enabled-state getter.",
}
UI = {"Dialog", "Control"}


def clean(code):
    """Mask comments and literals without moving source offsets."""
    return core.mask_source(code, False)


def symbol(value):
    """Accept literal GUI paths only."""
    if not re.fullmatch(r"gv_\w+(?:\.\w+|\[\d+\])*", value, re.ASCII):
        raise argparse.ArgumentTypeError("Expected gv_Name or gv_Record.lv_Field[0]")
    return value


def shape(path):
    """Group array elements under their full owning record."""
    return re.sub(r"\[[^\]]*\]", "[]", path)


def fields(code, external_sizes=None):
    """Walk map declarations only. Exclude locals and imported library internals."""
    from .frontend.storage import storage
    rows=storage(code,tuple(sorted(external_sizes.items()))) if external_sizes else storage(code)
    if rows is not None:
        for path,kind,loops in rows:
            yield path,kind,list(loops)
        return
    # Incomplete editor fragments do not necessarily form a compilation unit.
    decl = r"^[ \t]*(\w+)((?:\[\w+\])*)[ \t]+(%s)\s*(?:=[^;\n]*)?;"
    structs = {
        k: re.findall(decl % r"lv_\w+", body, re.MULTILINE)
        for k, body in re.findall(r"^struct\s+(\w+)\s*\{(.*?)^\};", code, re.MULTILINE | re.DOTALL)
    }
    # Whitespace does not identify a global. A script can declare gv_* inside
    # a function, while a genuine top-level variable may be indented.
    def roots():
        depth = 0
        start = 0
        for match in re.finditer(decl % r"(?:gv|gt)_\w+", code, re.MULTILINE):
            depth += code.count("{", start, match.start()) - code.count("}", start, match.start())
            start = match.start()
            if depth == 0:
                yield match.groups()

    def visit(t, dims, name, path, loops, parents):
        path += name
        loops = list(loops)
        for size in re.findall(r"\[(\w+)\]", dims):
            if not size.isdecimal():
                yield path, "DynamicArray", loops
                return
            i = "i" + str(len(loops))
            loops.append((i, size))
            path += "[" + i + "]"
        if t in structs and t not in parents:
            for field in structs[t]:
                yield from visit(*field, path + ".", loops, parents + [t])
        else:
            yield path, t, loops

    for root in roots():
        yield from visit(*root, "", [], [])


def discover(code):
    """Compatibility API for clients that only need GUI handle types."""
    return core.handle_hints([code])[0]


def read(path):
    """Accept both styles of UTF-8 exports produced by SC2."""
    return path.read_text("utf-8-sig")


def block(text):
    """Keep the editor-required indentation on every embedded Galaxy line."""
    return "\n" + "\n".join("            " + s for s in text.splitlines()) + "\n        "


def _editor_tree(root, scripts=(), names=(), prefix=""):
    """Keep live ElementTree nodes in the authoring document."""
    def identity(item):
        return item.get("Type", ""), item.get("Id", "")

    tree = root.find("Root")
    if tree is None:
        return [], 0, {}
    nodes = [node for node in root.findall("Element")
             if node.get("Type") in ("Category", "Trigger")]
    definitions = [
        (identity(node), node.find("Disabled") is None, node.findtext("Identifier") or "",
         [identity(child) for child in node.findall("Item")])
        for node in nodes
    ]
    items = [identity(item) if item.tag == "Item" else ("", "") for item in tree]
    order, position, bindings = core.gui_tree(
        items, tree.find("Disabled") is None, definitions,
        {key for key in scripts if key is not None}, list(names), prefix,
    )
    return [nodes[i] for i in order], position, {key: nodes[i] for key, i in bindings}


def gui_order(root):
    return _editor_tree(root)[0]


def after_scripts(root, ids):
    return _editor_tree(root, scripts=ids)[1] if ids else 0


arguments = core.arguments


def campaign_includes(root, code):
    """Match external includes while the original GUI still has its references."""
    local = {item.get("Id") for item in root.findall("Library") if item.get("Id")}
    used = {item.get("Library") for item in root.iter() if item.get("Library")}
    return core.campaign_includes(code, local, used)


def trigger_nodes(names, root, prefix=""):
    return _editor_tree(root, names=names, prefix=prefix)[2]
