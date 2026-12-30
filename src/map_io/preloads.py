"""Match the editable GUI startup action to its Galaxy code and emit preloads."""
from dataclasses import dataclass
import xml.etree.ElementTree as ET

from ums_scenario.native import map_core
from ums_scenario.editor_transaction import apply, snapshot
from .metadata import PLAYER_SLOTS


def register_banks(root, map_id, slots=PLAYER_SLOTS):
    """Replace only UMS-owned preloads. Preserve campaign-specific banks."""
    updated = map_core().bank_document(ET.tostring(root, encoding="unicode"), map_id, list(slots))
    tree = ET.fromstring(updated, parser=ET.XMLParser(target=ET.TreeBuilder(insert_comments=True)))
    root[:] = tree[:]


def _element(parent, index):
    # Rust indexes elements only, skipping comments and processing instructions.
    return [child for child in parent if isinstance(child.tag, str)][index]


def literal_preloads(root, trigger, load, map_id, slots=PLAYER_SLOTS):
    """Retain the caller's node identities while applying the native bank plan."""
    owner, index, _, _, edits = map_core().gui_startup(snapshot(root), list(slots), map_id=map_id)
    if _element(root, owner) is not trigger or _element(trigger, index) is not load:
        raise ValueError("Mismatched GUI startup action.")
    apply(root, edits)


@dataclass(frozen=True)
class Startup:
    root: ET.Element
    code: str
    trigger: ET.Element
    action: ET.Element
    map_id: str
    slots: tuple[int, ...]
    review: str


def load_site(code, expected_id=None):
    """Re-resolve the call after every rewrite that may shift source offsets."""
    return map_core().load_site(code, expected_id)


def prepare_startup(source, players, install=None):
    """Materialize the editor tree only after the native entry transaction."""
    from ums_scenario.analysis.call_graph import current_effects
    from ums_scenario.frontend.recovery_ast import _analysis

    xml, code, owner, index, map_id, review, slots = map_core().compiler_entry(
        _analysis(), current_effects(), source, install,
        None if players is None else list(players),
    )
    parser = ET.XMLParser(target=ET.TreeBuilder(insert_comments=True, insert_pis=True))
    root = ET.fromstring(xml, parser=parser)
    trigger = _element(root, owner)
    return Startup(root, code, trigger, _element(trigger, index), map_id, tuple(slots), review)
