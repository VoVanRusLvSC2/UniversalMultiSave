"""Link control-cursor proofs without modifying the cached syntax tree."""
from ..native import core


def linked_widgets(facts, external, *, guarded=()):
    """Import a family only when all its writers are accounted for.

    External is the set of sibling identifiers (or their source in an
    include scan). A helper or trigger used outside the proven call graph
    cannot establish where the implicit control stops being observable.
    """
    candidates = facts.get("flowControls")
    if not candidates:
        return facts
    positions, blocked = core.cursor_claims(facts, external, guarded)
    # Keep Recovery's original arguments and offsets. These records are
    # consumed by multiple independent checks on the packed script.
    known = list(facts.get("rawControls", ()))
    accepted = [candidates[i][0] for i in positions]
    return dict(facts, rawControls=sorted([*known, *accepted], key=lambda row: row[0]),
                controlEffects=[row for row in facts.get("controlEffects", ()) if row[0] not in blocked])
