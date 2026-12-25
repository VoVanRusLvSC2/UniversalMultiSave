"""Bind observed UI results to stable field coordinates at assignment time."""
from collections import defaultdict

from ..presentation import binding_key


def _address(field, kind, axes):
    path = field
    for axis in range(len(axes)):
        path = path.replace("[]", f"[i{axis}]", 1)
    key = '"' + binding_key(path, kind) + '"'
    return key + "".join(f'+"_"+IntToString({axis})' for axis in axes)


def claim_observed_fields(tree, state, other_sources, claims, sites):
    """Cover every assignment to a field or leave its prior observation route intact."""
    facts = tree["widgets"]
    excluded = {key for key, *_ in facts["factorySites"]}
    excluded.update(state.widget_recipes)
    excluded.update(state.scalar_widgets)
    excluded.update(state.guarded_widgets)
    excluded.update(state.borrowed_controls)
    excluded.update(facts["invalidWrites"])
    ends = {start: end for start, end, *_ in tree["calls"]}
    whole = set(tree.get("wholeRecords", ()))
    coordinates = {(field, start): axes for field, axes, start in facts["assignmentAxes"]}
    direct = {start for _, _, start in facts["directWidgets"]}
    groups = defaultdict(list)
    for field, kind, start in facts["directWidgets"] + facts["registrations"]:
        groups[field].append((kind, start))

    for field, writers in groups.items():
        root = field.split(".", 1)[0].split("[", 1)[0]
        if field in excluded or ("." in field and root in whole):
            continue
        if any(root in source for source in other_sources):
            continue
        pending = {}
        for kind, start in writers:
            if state.observed_widgets.get(field) != kind or start in claims:
                break
            if start not in sites and start not in direct:
                break
            axes = coordinates.get((field, start)) or ()
            if len(axes) != field.count("[]"):
                break
            # A native constructor can execute code between index evaluation
            # and assignment. Only LastCreated permits re-reading a simple index.
            if start in direct and any(not axis.isdecimal() for axis in axes):
                break
            key = _address(field, kind, axes)
            control = str(kind == "Control").lower()
            pending[start] = ends[start], f"UMSL47_Claim({key},{control},"
        else:
            claims.update(pending)
            state.direct_claims.add(field)
