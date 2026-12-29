"""Parse editor symbols, declarations and stable field paths."""

from .native import core

import argparse
import re

PATH = r"gv_\w+(?:\.\w+|\[[^\n;\]]*\])*"
TYPES = dict(core.FIELD_TYPES)
LIVE = dict(core.FIELD_LIVE)
PARTIAL = dict(core.FIELD_LIMITS)
UI = set(core.FIELD_UI)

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
    sizes = tuple(sorted((external_sizes or {}).items()))
    rows = storage(code, sizes, allow_fragment=True)
    for path, kind, loops in rows:
        yield path, kind, list(loops)


def discover(code):
    """Compatibility API for clients that only need GUI handle types."""
    return core.handle_hints([code])[0]


def read(path):
    """Accept both styles of UTF-8 exports produced by SC2."""
    return path.read_text("utf-8-sig")


def block(text):
    """Keep the editor-required indentation on every embedded Galaxy line."""
    return "\n" + "\n".join("            " + s for s in text.splitlines()) + "\n        "


def editor_snapshot(root):
    """Keep live ElementTree nodes in the authoring document."""
    def identity(item):
        return item.get("Type", ""), item.get("Id", "")

    tree = root.find("Root")
    if tree is None:
        return [], ([], False, [])
    nodes = [node for node in root.findall("Element")
             if node.get("Type") in ("Category", "Trigger", "FunctionDef")]
    definitions = [
        (identity(node), node.find("Disabled") is None, node.findtext("Identifier") or "",
         [identity(child) for child in node.findall("Item")])
        for node in nodes
    ]
    items = [identity(item) if item.tag == "Item" else ("", "") for item in tree]
    return nodes, (items, tree.find("Disabled") is None, definitions)


def _editor_tree(root, scripts=(), names=(), prefix=""):
    nodes, snapshot = editor_snapshot(root)
    order, position, bindings, actions = core.gui_tree(
        *snapshot,
        {key for key in scripts if key is not None}, list(names), prefix,
    )
    return ([nodes[i] for i in order], position,
            {key: nodes[i] for key, i in bindings}, [nodes[i] for i in actions])


def gui_actions(root):
    return _editor_tree(root)[3]


def gui_order(root):
    return _editor_tree(root)[0]


def after_scripts(root, ids):
    return _editor_tree(root, scripts=ids)[1] if ids else 0


arguments = core.arguments


def campaign_includes(root, code):
    """Match external includes while the original GUI still has its references."""
    local = {item.get("Id") for item in root.findall("Library") if item.get("Id")}
    used = {item.get("Library") for item in root.iter() if item.get("Library")}
    return dict(core.campaign_includes(code, local, used))


def trigger_nodes(names, root, prefix=""):
    return _editor_tree(root, names=names, prefix=prefix)[2]
