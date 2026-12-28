"""Per-project Galaxy declaration inventory and UI ownership proofs."""
from functools import lru_cache
import json
from pathlib import Path

from ..native import core
from ..frontend.recovery_ast import index


@lru_cache(maxsize=1)
def _catalog():
    folder = Path(__file__).parents[1] / "catalog"
    return core.native_classes(
        (folder / "signatures.json").read_text("utf8"),
        (folder / "sdk_types.json").read_text("utf8"),
    )


def native_classes():
    return json.loads(_catalog())


def gui_catalog():
    filename = Path(__file__).parents[1] / "catalog/gui_types.json"
    return json.loads(filename.read_text("utf8"))


def _type_facts(tree):
    if tree["errors"]:
        return None
    state = tree["state"]
    return json.dumps((
        tree["functions"], tree["calls"], state["globals"], state["records"],
        state["aliases"], state["locals"], tree.get("conditionalLast", ()),
    ), ensure_ascii=False, separators=(",", ":"))


def data_inventory(sources):
    """Report source types separately from actual generated property bindings."""
    facts = [(str(path), text, _type_facts(index(text))) for path, text in sources.items()]
    return core.type_audit(_catalog(), list(gui_catalog().items()), facts)


def aliases_for(sources):
    aliases = {}
    for source in sources:
        if "typedef" not in source:
            continue
        tree = index(source)
        if tree["errors"]:
            continue
        for name, kind, dims, line in tree["state"]["aliases"]:
            value = (kind, dims)
            if aliases.setdefault(name, value) != value:
                raise ValueError(f"Ambiguous type alias {name}")
    return aliases


def durable_widgets(sources, guards=None):
    """Allow only non-escaping paths with a single creation site and living parent.

    Array elements share one lifetime proof. An escape of the containing record
    invalidates its descendants, including all indexed variants.
    """
    sites = []
    for file_id, source in enumerate(sources):
        tree = index(source)
        if tree["errors"]:
            return {}
        facts = tree.get("widgets")
        if not facts:
            continue
        if facts["all"] or (facts["late"] and (guards is None or file_id == 0)):
            return {}
        sites.append((file_id, list(map(tuple, facts["made"])),
                      [*facts["destroyed"], *facts["escaped"]], facts["late"]))
    rows, late = core.widget_bindings(sites)
    if guards is not None:
        guards.update(late)
    return dict(rows)


def guard_widgets(exported, files, state):
    from ..templates import galaxy
    guards = {}
    paths = list(files)
    widgets = durable_widgets([exported, *files.values()], guards)
    if not guards:
        state.widgets = widgets
        return
    if not widgets:
        return
    # Add a tombstone only at a complete statement in an owned local script.
    # Neither a condition nor the user-supplied argument is executed twice.
    marker = galaxy("DialogTombstone").strip()
    replacements = {
        paths[i - 1]: core.guard_dialogs(files[paths[i - 1]], offsets, marker)
        for i, offsets in guards.items()
    }
    files.update(replacements)
    state.guarded_widgets = widgets
