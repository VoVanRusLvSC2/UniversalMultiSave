"""Check XML ownership before binding editor-generated anonymous record members."""

import re
import xml.etree.ElementTree as ET

from ..source import clean, fields

RECORD = re.compile(r"^struct\s+(gs_\w+)\s*\{(.*?)^\};", re.M | re.S)
MEMBER = re.compile(r"^\s*(\w+)((?:\[\d+\])*)\s+lv_(\w+)\s*;", re.M)
RANDOM = re.compile("[a-z]{16}")


def compatible(declaration, node, records):
    """Match the editor's inclusive array maxima and underlying Galaxy representation."""
    kind, dims, name = declaration
    info = node.find("VariableType")
    if info is None or info.find("Type") is None:
        return False
    xml = info.find("Type").get("Value")
    if xml == "struct":
        if kind not in records:
            return False
    elif xml != kind and xml not in {
        "int": {
            "preset",
            "control",
            "dialog",
            "timerwindow",
            "objective",
            "ping",
            "cutscene",
        },
        "string": {"userinstance", "filepath", "gamelink"},
    }.get(kind, set()):
        return False
    sizes = [item.get("Value", "") for item in info.findall("ArraySize")]
    if not all(item.isdecimal() for item in sizes):
        return False
    return dims == "".join(f"[{int(size) + 1}]" for size in sizes)


def pin_fields(root, code, reference=None):
    """Pin names only in matching records. Return the exact eligible field paths."""
    plain = clean(code)
    structs = RECORD.findall(plain)
    definitions = root.findall("Element[@Type='Structure']")
    variables = {v.get("Id"): v for v in root.findall("Element[@Type='Variable']")}
    if len(structs) != len(definitions):
        return {}
    reference = clean(reference) if reference is not None else None
    others = dict(RECORD.findall(reference)) if reference is not None else None
    pins = {}
    records = dict(structs)
    for (record, body), node in zip(structs, definitions):
        declarations = MEMBER.findall(body)
        members = [
            variables[v.get("Id")]
            for v in node.findall("Variable[@Type='Variable']")
            if v.get("Id") in variables
            and variables[v.get("Id")].find("Disabled") is None
        ]
        if len(declarations) != len(members) or not all(
            compatible(decl, member, records)
            for decl, member in zip(declarations, members)
        ):
            continue

        def signature(items):
            return [(k, d, "" if RANDOM.fullmatch(n) else n) for k, d, n in items]

        verified = others is None or signature(declarations) == signature(
            MEMBER.findall(others.get(record, ""))
        )
        for (_, _, name), member in zip(declarations, members):
            if not RANDOM.fullmatch(name):
                continue
            if member.find("Identifier") is None:
                field = ET.Element("Identifier")
                field.text = name
                member.insert(0, field)
            if verified and member.findtext("Identifier") == name:
                pins[(record, "lv_" + name)] = member.get("Id")

    # A name alone is not an identity. Bind only the matching root and record.
    roots = dict(
        (gv, t)
        for t, gv in re.findall(r"^(gs_\w+)(?:\[\d+\])*\s+(gv_\w+)\s*;", plain, re.M)
    )
    accepted = {}
    for path, _, _ in fields(plain):
        parts = re.sub(r"\[[^\]]+\]", "", path).split(".")
        if len(parts) != 2 or not (uid := pins.get((roots.get(parts[0]), parts[1]))):
            continue
        if reference is not None:
            decl = (
                r"^"
                + re.escape(roots[parts[0]])
                + r"((?:\[\d+\])*)\s+"
                + re.escape(parts[0])
                + r"\s*;"
            )
            if re.findall(decl, plain, re.M) != re.findall(decl, reference, re.M):
                continue
        accepted[path] = uid
    return accepted
