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
        plans = [row for row in facts.get("panelRows", ()) if row and row[0][0]==panel]
        if len(plans)!=1 or {r[0] for r in plans[0][1:]}!=set(state.panel_roots[panel][1]):
            continue
        members = {r[0] for r in plans[0]}
        if any(name.split("[")[0] in text for name in members for text in other_sources):
            continue
        waits = set()
        for (fn,local),fields,_ in facts.get("borrowedControls", ()):
            if members.intersection(fields):
                if local not in state.control_locals.get(fn, ()):
                    break
                waits.add((fn,local))
        else:
            state.panel_rows[host] = plans[0], sorted(waits)
