"""Project editor ownership and apply only native, verified identity edits."""
from ..editor_transaction import apply, snapshot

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

    if "gs_" not in code:
        return {}
    edits, pins = core.pin_records(_analysis(), snapshot(root), code, reference)
    apply(root, edits)
    return pins


def global_ids(source, root, code, revision=None):
    """Match root and category objects using every available label locale."""
    from ..frontend.recovery_ast import _analysis

    locales = [path.read_text("utf-8-sig")
               for path in source.glob("*.SC2Data/LocalizedData/TriggerStrings.txt")]
    return core.record_globals(_analysis(), snapshot(root), code, locales, revision or "")


def unused_members(source, rows):
    """Prove that a handle has neither a direct use nor a parent value escape."""
    from ..frontend.recovery_ast import index
    return core.unused_handles(rows, index(source))
