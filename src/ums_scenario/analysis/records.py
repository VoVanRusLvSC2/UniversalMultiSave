"""Check XML ownership before binding editor-generated anonymous record members."""

import re
import json
from pathlib import Path
from functools import lru_cache
import xml.etree.ElementTree as ET

from ..source import clean, fields

RECORD = re.compile(r"^struct\s+(gs_\w+)\s*\{(.*?)^\};", re.M | re.S)
MEMBER = re.compile(r"^\s*(\w+)((?:\[\d+\])*)\s+lv_(\w+)\s*;", re.M)
RANDOM = re.compile("[a-z]{16}")


@lru_cache(maxsize=1)
def preset_types():
    path=Path(__file__).parents[1]/"catalog/gui_presets.json"
    return json.loads(path.read_text(encoding="utf-8"))


def compatible(declaration, node, records):
    """Match the editor's inclusive array maxima and underlying Galaxy representation."""
    kind, dims, name = declaration
    info = node.find("VariableType")
    if info is None or info.find("Type") is None:
        return False
    xml = info.find("Type").get("Value")
    target=info.find("TypeElement")
    if xml=="preset" and target is not None and target.get("Library")=="Ntve" and target.get("Type")=="Preset":
        xml=preset_types().get(target.get("Id"),xml)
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
    for path, _, _ in fields(code):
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


def global_ids(source, root, code, revision=None):
    """Match root/category GUI objects to declarations by unique ID, spelling and shape."""
    from collections import defaultdict
    from ..frontend.storage import storage
    rows = storage(code)
    if rows is None:
        return {}, {}
    labels = defaultdict(set)
    for path in source.glob("*.SC2Data/LocalizedData/TriggerStrings.txt"):
        for line in path.read_text("utf-8-sig").splitlines():
            key, _, label = line.partition("=")
            parts = key.split("/")
            if len(parts)==3 and parts[1]=="Name" and parts[0] in {"Trigger","Variable"}:
                labels[parts[0],parts[2]].add(label)
    top = {(n.get("Type"),n.get("Id")) for scope in [root.find("Root"), *root.findall("Element[@Type='Category']")]
           if scope is not None for n in scope.findall("Item")}
    names = defaultdict(set)
    nodes = {}
    for node in root.findall("Element"):
        kind, uid = node.get("Type"),node.get("Id")
        if kind not in {"Trigger","Variable"} or (kind,uid) not in top or node.find("Disabled") is not None:
            continue
        fixed=node.findtext("Identifier")
        for value in ([fixed] if fixed else labels[kind,uid]):
            if not re.fullmatch(r"[a-z ()-]+",value):
                continue
            spelling=re.sub("[ ()-]","",value)
            if len(spelling)==16:
                names[kind,spelling].add(uid)
                nodes[kind,uid]=node
    variables, triggers = {}, {}
    for path,kind,loops in rows:
        key=path.split("[")[0]
        if "." in path or not re.fullmatch(r"(?:gt|gv)_[a-z]{16}",key):
            continue
        gui="Trigger" if key.startswith("gt_") else "Variable"
        ids=names[gui,key[3:]]
        if len(ids)!=1:
            continue
        uid=next(iter(ids))
        dims="".join(f"[{size}]" for _,size in loops)
        if gui=="Trigger" and kind=="trigger" and not loops:
            triggers[uid]=key[3:]
        elif gui=="Variable" and compatible((kind,dims,key),nodes[gui,uid],{}):
            variables[path]=uid
    # Editor-generated names in nested records are stable within the exact
    # script revision. Never reuse that identity for a second export.
    if revision:
        from collections import Counter
        unique = Counter(path for path, _, _ in rows)
        for path, kind, loops in rows:
            if (unique[path] == 1 and kind != "DynamicArray" and path.startswith("gv_")
                    and re.search(r"\.lv_[a-z]{16}\b", path)):
                variables[path] = "script:" + revision + "/" + path
    return variables,triggers


def unused_members(source, rows):
    """Prove that a handle has neither a direct use nor a parent value escape."""
    from ..frontend.recovery_ast import index
    # GUI and script-only maps can both declare unused record members.
    # A missing read alone is insufficient. Neither the member nor any
    # parent record may have a write, initializer, copy or opaque use.
    candidates = [path for path, kind, _ in rows if kind in {"actor","region","revealer"} and "." in path]
    if not candidates:
        return set()
    tree = index(source)
    if tree["errors"]:
        return set()
    unused = set(tree.get("unusedMembers", ()))
    escaped = set(tree.get("wholeRecords", ()))
    result = set()
    for path in candidates:
        names = re.sub(r"\[i\d+\]", "", path).split(".")
        if (names[0].startswith("gv_") and all(n.startswith("lv_") for n in names[1:])
                and names[-1] in unused and not escaped.intersection(names[:-1])):
            result.add(path)
    return result
