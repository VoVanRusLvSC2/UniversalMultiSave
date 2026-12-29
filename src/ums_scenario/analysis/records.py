"""Project editor ownership and apply only native, verified identity edits."""
import xml.etree.ElementTree as ET

from ..native import core


def _shape(node):
    info = node.find("VariableType")
    if info is None:
        return "", [], ""
    kind = info.find("Type")
    target = info.find("TypeElement[@Type='Preset'][@Library='Ntve']")
    return (
        kind.get("Value", "") if kind is not None else "",
        [e.get("Value", "") for e in info.findall("ArraySize")],
        target.get("Id", "") if target is not None else "",
    )


def compatible(declaration, node, records):
    """Diagnostic adapter for already formatted declaration dimensions."""
    kind, dims, _ = declaration
    axes = dims[1:-1].split("][") if dims else []
    if not all(n.isascii() and n.isdecimal() for n in axes):
        return False
    return core.record_compatible(kind, list(map(int, axes)), _shape(node), kind in records)


def pin_fields(root, code, reference=None):
    """Pin only the variable indices selected by the Recovery declaration pass."""
    from ..frontend.recovery_ast import _analysis

    records = root.findall("Element[@Type='Structure']")
    if not records:
        return {}
    variables = root.findall("Element[@Type='Variable']")
    edits, pins = core.pin_records(
        _analysis(), code, reference,
        [[ref.get("Id", "") if not ref.get("Library") else ""
          for ref in node.findall("Variable[@Type='Variable']")] for node in records],
        [(v.get("Id", ""), v.find("Disabled") is not None, v.findtext("Identifier"), _shape(v))
         for v in variables],
    )
    for index, name in edits:
        field = ET.Element("Identifier")
        field.text = name
        variables[index].insert(0, field)
    return pins


def global_ids(source, root, code, revision=None):
    """Match root and category objects using every available label locale."""
    from ..frontend.storage import storage

    rows = storage(code)
    if rows is None:
        return {}, {}
    scopes = [*root.findall("Root"), *root.findall("Element[@Type='Category']")]
    top = {(n.get("Type"), n.get("Id")) for scope in scopes
           for n in scope.findall("Item") if not n.get("Library")}
    nodes = []
    for node in root.findall("Element"):
        kind, uid = node.get("Type"), node.get("Id")
        if kind in {"Trigger", "Variable"} and uid and (kind, uid) in top and node.find("Disabled") is None:
            nodes.append((kind, uid, node.findtext("Identifier"), _shape(node)))
    locales = [path.read_text("utf-8-sig")
               for path in source.glob("*.SC2Data/LocalizedData/TriggerStrings.txt")]
    return core.record_globals(rows, nodes, locales, revision or "")


def unused_members(source, rows):
    """Prove that a handle has neither a direct use nor a parent value escape."""
    from ..frontend.recovery_ast import index
    return core.unused_handles(rows, index(source))
