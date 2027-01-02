"""Link control-cursor proofs without modifying the cached syntax tree."""
from ..native import core


def linked_widgets(facts, external, *, guarded=(), children=None):
    """Import a family only when all its writers are accounted for.

    External is the set of sibling identifiers (or their source in an
    include scan). A helper or trigger used outside the proven call graph
    cannot establish where the implicit control stops being observable.
    """
    if children and facts.get("dispatchControls"):
        # Match the builder linker. The cursor proof does not authorize
        # standalone reconstruction or bypass a second writer in the tree.
        candidates=list(facts.get("flowControls", ()))
        for row, symbols in facts["dispatchControls"]:
            sites=facts["widgetOwners"]
            path,role,owner=sites[row[0]]
            expected=children.get(path)
            links=[i for site,i in facts.get("dispatchParents",()) if site==row[0]]
            implicit=(owner.startswith("#") and len(links)==1 and 0<=links[0]<len(sites)
                      and tuple(sites[links[0]])==(expected,"Dialog",owner)
                      and sum(role=="Dialog" and (name==expected or token==owner)
                              for name,role,token in sites)==1)
            if (role=="Control" and "[" not in path and (expected==owner or implicit)
                and row[1] in {"c_triggerControlTypeLabel","c_triggerControlTypeImage",
                               "c_triggerControlTypeButton","c_triggerControlTypeEditBox"}):
                candidates.append([row,symbols])
        facts=dict(facts,flowControls=candidates)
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
