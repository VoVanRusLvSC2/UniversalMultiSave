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
    # A retirement marker protects the window only. Add slot stamps for
    # children when every handoff has the same independently observed host.
    hosts = defaultdict(list)
    for name, kind, owner in facts["widgetOwners"]:
        if kind == "Control":
            hosts[name].append(owner)
    guarded = {name: parent for name, parent in state.guarded_widgets.items()
               if name != parent and state.observed_widgets.get(parent) == "Dialog"
               and parent not in facts["invalidWrites"] and set(hosts[name]) == {parent}}
    excluded.update(state.guarded_widgets.keys() - guarded.keys())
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
        isolated = field in guarded
        if isolated and (len(hosts[field]) != len(writers) or any(start in direct for _,start in writers)):
            continue
        expected = "Control" if isolated else state.observed_widgets.get(field)
        for kind, start in writers:
            if expected != kind or start in claims:
                break
            if not isolated and start not in sites and start not in direct:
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
            if isolated:
                sites.update(dict.fromkeys(pending, "DialogControlLastCreated"))
                state.observed_widgets[field] = "Control"
            claims.update(pending)
            state.direct_claims.add(field)

    _panel_templates(facts, state, groups, claims)
    # A retained dialog can have a tombstone without an ordinary field
    # claim. Stamp its unique constructor too, never a later ID lookup.
    for panel,host,start,block,axis in facts.get("panelRoots", ()):
        if (groups[panel]!=[("Control",start)] or panel not in state.direct_claims
                or len(groups[host])!=1 or groups[host][0][0]!="Dialog"
                or groups[host][0][1]>=start or host in facts["invalidWrites"]
                or any(host in body for body in other_sources)):
            continue
        members={child for child,info in state.panel_templates.items()
                 if info[0]==panel and info[4:6]==(block,axis)}
        if not members or any(parent==panel and child not in members
                              for child,_,parent in facts["widgetOwners"]):
            continue
        pos=groups[host][0][1]
        if host not in state.direct_claims:
            if (state.guarded_widgets.get(host)!=host or pos in claims or
                    sites.get(pos)!="DialogLastCreated" or pos not in ends):
                continue
            key=_address(host,"Dialog",())
            claims[pos]=ends[pos],f"UMSL47_Claim({key},false,"
        state.panel_roots[panel]=(host,sorted(members))
    from .panel_shells import collect
    collect(facts, state, groups, claims, other_sources)


def _panel_templates(facts, state, groups, claims):
    """Match the complete writer set, including literal columns of borrowed arrays."""
    families = defaultdict(list)
    for name, *site in facts.get("panelSites", ()):
        families[name].append(site)
    for name, sites in families.items():
        sites.sort(key=lambda row: row[4])
        parent, kind, layout, _, first, block, axes = sites[0]
        if (name not in state.direct_claims and name not in state.borrowed_controls
                or parent not in state.direct_claims or len(groups[parent])!=1
                or groups[parent][0][0]!="Control" or groups[parent][0][1]>=first
                or parent in state.guarded_widgets or name in state.guarded_widgets
                or name in facts["invalidWrites"] or len(groups[name])!=len(sites)
                or set(groups[name])!={("Control",row[3]) for row in sites}
                or any(row[3] not in claims or row[:3]!=sites[0][:3] or row[5]!=block
                       or row[6][0]!=axes[0] or len(row[6])!=len(axes) for row in sites)):
            continue
        # The generated inner loop visits columns in ascending order. Never
        # reorder interleaved or reversed author assignments into this loop.
        if len(axes)==1 and len(sites)!=1:
            continue
        if len(axes)==2:
            columns=[int(row[6][1]) for row in sites]
            if columns!=sorted(set(columns)):
                continue
        suffix=kind.removeprefix("c_triggerControlType")
        if suffix in {"Label","Image"} and layout==f'"TriggerDialogFrame/TriggerControl{suffix}Template"':
            state.panel_templates[name]=(parent,kind,layout,first,block,axes[0],sites[-1][4])


def claim_branch_controls(tree, state, other_sources, factories):
    """Stamp inside a taken branch, never from an unconditional trailing getter.

    A fallthrough can return another widget. Restrict this proof to plain
    globals so no destination expression moves ahead of the assignment.
    """
    facts = tree["widgets"]
    mixed = {name for name, *_ in facts["registrations"] + facts["directWidgets"]}
    globals_ = {name for name, kind, dims, _ in tree["state"]["globals"]
                if kind == "int" and not dims}
    groups = defaultdict(list)
    for name, end in facts["factorySites"]:
        groups[name].append(end)
    stamps = {}
    for name, sites in groups.items():
        if (name not in globals_ or name in mixed or not factories.issuperset(sites)
                or state.observed_widgets.get(name) != "Control"
                or any(name in source for source in other_sources)):
            continue
        key = binding_key(name, "Control")
        state.branch_claims[name] = len(sites)
        stamps.update(dict.fromkeys(sites, f' UMSL47_Claim("{key}",true,UMSL47_DialogControlLastCreated());'))
    return stamps
