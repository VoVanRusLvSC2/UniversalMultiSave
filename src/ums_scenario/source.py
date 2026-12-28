"""Parse editor symbols, declarations and stable field paths."""

from .native import core

import argparse
import re

TOKEN = re.compile(r'//[^\n]*|/\*.*?\*/|"(?:\\.|[^"\\])*"', re.DOTALL)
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
    if core is not None:
        masked = core.mask_source(code, False)
        if masked is not None:
            return masked
    return TOKEN.sub(lambda m: re.sub(r"[^\n]", " ", m[0]), code)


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
    """Infer integer handles from typed constructors, defaults and native operations."""
    hints = {}

    def add(path, kind):
        kind = kind.replace("DialogControl", "Control")
        hints.setdefault(shape(path), set()).add(kind)

    for path, kind in re.findall(
        r"\b("
        + PATH
        + r")\s*=\s*(?:c_invalid)?(DialogControl|Dialog|TimerWindow|Ping|Cutscene|Objective)(?:Id\b|LastCreated|Create\w*|Hookup)",
        code,
    ):
        add(path, kind)
    for kind, path in re.findall(
        r"\b(DialogControl|Dialog)(?:SetVisible|SetSize|SetPosition|IsVisible|SetProperty\w+|Destroy)\s*\(\s*("
        + PATH
        + r")\s*[,)]",
        code,
    ):
        add(path, kind)
    for path in re.findall(r"\b(" + PATH + r")\s*=\s*c_cutsceneNone", code):
        add(path, "Cutscene")
    return {p: next(iter(k)) if len(k) == 1 else "Ambiguous" for p, k in hints.items()}


def read(path):
    """Accept both styles of UTF-8 exports produced by SC2."""
    return path.read_text("utf-8-sig")


def block(text):
    """Keep the editor-required indentation on every embedded Galaxy line."""
    return "\n" + "\n".join("            " + s for s in text.splitlines()) + "\n        "


def gui_order(root):
    """Match editor declarations to enabled GUI definitions in tree order."""
    nodes = {(e.get("Type"), e.get("Id")): e for e in root.findall("Element")}

    def walk(parent):
        if parent.find("Disabled") is not None:
            return
        for item in parent.findall("Item"):
            kind = item.get("Type")
            node = nodes.get((kind, item.get("Id")))
            if node is None or node.find("Disabled") is not None:
                continue
            if kind == "Category":
                yield from walk(node)
            if kind == "Trigger":
                yield node

    return list(walk(root.find("Root")))


def arguments(text):
    """Split only on outer commas. Strings can contain commas or parentheses."""
    if not text.strip():
        return []
    start = depth = 0
    values = []
    for i, c in enumerate(clean(text)):
        if c in "([":
            depth += 1
        if c in ")]":
            depth -= 1
        if depth < 0:
            raise ValueError("invalid call expression")
        if c == "," and not depth:
            values.append(text[start:i].strip())
            start = i + 1
    if depth:
        raise ValueError("unbalanced arguments")
    return values + [text[start:].strip()]


def campaign_includes(root, code):
    """Match the editor's external includes to its InitLib calls in order.

    Detached GUI actions can remove the editor's last reference to a library
    used in a worker. Local libraries are defined in the map itself.
    """
    header = code.split("// Library:", 1)[0].split("// Global Structures", 1)[0]
    paths = re.findall(r'(?m)^include "(TriggerLibs/[\w./-]+)"', header)
    init = re.search(r"(?ms)^void InitLibs\s*\(\s*\)\s*\{(.*?)^\}", clean(code))
    if not init or not paths:
        return {}
    local = {item.get("Id") for item in root.findall("Library")}
    calls = re.findall(r"\blib(\w+)_InitLib\(\);", init[1])
    ids = [name for name in calls if name not in local]
    if len(ids) != len(paths):
        return {}
    used = {elem.get("Library") for elem in root.iter()}
    return {name: path for name, path in zip(ids, paths) if name in used and name != "Ntve"}


def trigger_nodes(names, root, prefix=""):
    """Match explicit IDs first. Converted maps can reorder declarations."""
    order = gui_order(root)
    explicit = {prefix + "gt_" + (node.findtext("Identifier") or ""): node for node in order}
    if len(explicit) == len(order) == len(names) and set(names) == explicit.keys():
        return explicit
    return dict(zip(names, order))
