"""Link control-cursor proofs without modifying the cached syntax tree."""
from collections import Counter, defaultdict


def linked_widgets(facts, external, *, guarded=()):
    """Import a family only when all its writers are accounted for.

    External is the set of sibling identifiers (or their source in an
    include scan). A helper or trigger used outside the proven call graph
    cannot establish where the implicit control stops being observable.
    """
    candidates = facts.get("flowControls")
    if not candidates:
        return facts
    sites = facts["widgetOwners"]
    # A flow proof only identifies the control kind. For a split builder,
    # its guarded parent comes from a distinct allocation analysis. Join
    # the proofs by site, never by assuming every unknown owner is safe.
    conditional = set()
    if guarded:
        origins = dict(facts.get("cursorCandidates", ()))
        for site, calls in facts.get("cursorRequirements", ()):
            if calls and site in origins and sites[site][0] in guarded:
                conditional.add(site)
    pending = defaultdict(list)
    blocked = set()
    for row, symbols in candidates:
        field, role, owner = sites[row[0]]
        root = field.split(".", 1)[0].split("[", 1)[0]
        if (role != "Control" or (owner == "?" and row[0] not in conditional) or root in external
                or any(name in external for name in symbols)):
            blocked.add(field)
        pending[field].append(row)

    known = list(facts.get("rawControls", ()))
    actual = Counter(i for i, *_ in known)
    for rows in pending.values():
        actual.update(r[0] for r in rows)
    for i, (name, role, _) in enumerate(sites):
        if name in pending and (role != "Control" or actual[i] != 1):
            blocked.add(name)
    accepted = [row for field, values in pending.items() if field not in blocked for row in values]
    return dict(facts, rawControls=sorted([*known, *accepted], key=lambda row: row[0]),
                controlEffects=[row for row in facts.get("controlEffects", ()) if row[0] not in blocked])
