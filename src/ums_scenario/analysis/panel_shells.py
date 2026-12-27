"""Associate the two publications of a panel host with one dialog generation."""
from collections import defaultdict


def collect(facts, state, groups, claims, other_sources):
    if (not facts.get("panelShells") or facts.get("unknownRetirement")
            or facts.get("opaqueRetirement") or facts.get("all")):
        return
    origins = defaultdict(list)
    for name, role, owner in facts["widgetOwners"]:
        if role == "Dialog":
            origins[name].append(owner)
    effects = {name:(count, set(writes), set(children), escapes)
               for name,count,writes,children,escapes in facts["windowEffects"]}
    for panel,host,base,index,modal,before,after in facts["panelShells"]:
        array = base+"[]"
        cell = f"{base}[{index}]"
        if (state.panel_roots.get(panel, (None,))[0] != host or host == base
                or len(origins[host]) != 1 or not origins[host][0].startswith("#")
                or origins[array].count(origins[host][0]) != 1
                or (cell not in state.observed_cells and array not in state.direct_claims)
                or (state.guarded_widgets.get(host) != host and host not in state.direct_claims)
                or any(base in other for other in other_sources)
                or array in facts["invalidWrites"] or host not in effects or array not in effects):
            continue
        count, writes, children, escapes = effects[host]
        if (count != 1 or escapes or effects[array][3]
                or writes - {"DialogSetVisible","DialogIsVisible","DialogSetSize","DialogSetImageVisible"}
                or children - {"DialogControlCreate","libNtve_gf_CreateDialogItemImage"}
                or effects[array][1] - {"DialogSetVisible","DialogIsVisible","DialogSetImageVisible","EventDialogOwnerRead"}):
            continue
        # A nonliteral cell write could replace this alias with an unrelated
        # window. Require a stamped assignment for every array publication.
        cells = [(slot,pos) for name,slot,pos in facts["literalSlots"] if name == array]
        if (len(cells) != len(groups[array]) or sum(slot==index for slot,_ in cells) != 1
                or any(pos not in claims for _,pos in cells)
                or groups[host][0][1] not in claims):
            continue
        state.panel_shells[host] = (panel,cell,modal,before,after)
