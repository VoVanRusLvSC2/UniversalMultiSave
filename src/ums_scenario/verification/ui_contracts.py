"""Describe evidence from UI reconstruction without changing runtime bindings.

Only a complete private ownership proof can promote a window. An observed
constructor alone says nothing about unobserved properties in its template.
"""


from ..compiler.ui_candidates import Candidate, Origin


def describe_layouts(report, routes):
    """Distinguish template routes from ordinary control handles."""
    sizes = {path: len(bindings) for path, bindings in routes}
    for i, entry in enumerate(report):
        parts = entry.split("\t", 3)
        if (len(parts) == 4 and parts[:2] == ["Partial", "Control"]
                and parts[2] in sizes and parts[3] == "Existing control"):
            report[i] = ("\t".join(parts[:3]) + f"\tStock layout with {sizes[parts[2]]} binding rules. "
                         "Internal template properties are not verified.")


def describe_widgets(report, *, children, builders, eligible, shared_recipes,
                     private, flag_panels, staged, verified_controls):
    """Record the strongest established contract for each existing report row."""
    # A shared child may have a constructor and still carry opaque template
    # state. Do not promote its parent based on a competing private proof.
    proven_children = verified_controls.keys() - set(shared_recipes)
    for i, entry in enumerate(report):
        parts = entry.split("\t", 3)
        if len(parts) != 4 or parts[0] != "Partial":
            continue
        _, kind, path, reason = parts
        if path in getattr(shared_recipes, "artwork", {}):
            subtype = shared_recipes.artwork[path]
            if path in getattr(shared_recipes, "derived_art", {}):
                report[i] = (f"Supported\tControl\t{path}\tShared overlay {subtype}. "
                             "Sibling consensus, membership, placement, retirement and mapped properties checked. "
                             "Localized text verified by payload presence.")
                continue
            report[i] = (f"Supported\tControl\t{path}\tShared scalar {subtype}. Named window, single writer, "
                         "future retirement, membership, placement and seat journal checked. "
                         "Localized text verified by payload presence.")
            continue
        if path in getattr(shared_recipes, "lists", ()):
            report[i] = (f"Supported\tControl\t{path}\tShared fixed list. Factory, owner, membership, "
                         "placement, row count and selection checked. Localized labels verified by presence.")
            continue
        if path in getattr(shared_recipes, "edits", ()):
            report[i] = (f"Supported\tControl\t{path}\tShared native edit box. Seat membership, owner, "
                         "placement, flags and live edit text checked.")
            continue
        if path in getattr(shared_recipes, "seat_captions", ()):
            report[i] = (f"Supported\tControl\t{path}\tShared label with per-player captions. Factory, owner, "
                         "membership, placement and style checked. Localized text verified by presence.")
            continue
        if path in getattr(shared_recipes, "native_labels", ()):
            report[i] = (f"Supported\tControl\t{path}\tShared native label. Static constructor, owner, seat aliases, "
                         "future retirement and placement checked. Localized text verified by presence.")
            continue
        if path in getattr(shared_recipes, "labels", ()):
            report[i] = (f"Supported\tControl\t{path}\tShared stock label. Factory, membership, owner, "
                         "placement, style, tint and seat flags checked. Localized text verified by presence.")
            continue
        if path in getattr(shared_recipes, "buttons", ()):
            report[i] = (f"Supported\tControl\t{path}\tShared stock button. Membership, owner, layout, "
                         "seat flags and declared click routes checked. Text verified by presence.")
            continue
        if path in getattr(shared_recipes, "checkboxes", ()):
            report[i] = (f"Supported\tControl\t{path}\tShared stock checkbox. Factory, membership, owner, "
                         "placement, checked state, seat flags and wildcard event route checked.")
            continue
        if path in getattr(shared_recipes, "retired", ()):
            report[i] = (f"Supported\tDialog\t{path}\tClosed shared window. Constructor, alias roster, "
                         "future retirement, mapped visibility and geometry checked. Children audited individually.")
            continue
        if path in getattr(shared_recipes, "windows", ()):
            report[i] = (f"Partial\tDialog\t{path}\tShared aliases, empty cells, mapped visibility and fullscreen checked. "
                         "Future window retirement not proven.")
            continue
        if path in shared_recipes:
            report[i] = f"Partial\t{kind}\t{path}\tShared constructor and seat state. Unobserved template properties excluded."
            continue
        if kind == "Control" and path in children and reason == "Existing control":
            if path in staged:
                kind_name=staged[path][0].removeprefix("staged_")
                detail = ("Caption presence and style checked against the journal." if kind_name=="label"
                          else "Artwork uses the setter journal." if kind_name=="image" else "Static constructor arguments.")
                report[i]=(f"Supported\tControl\t{path}\tStaged private startup {kind_name} under {children[path][0]}. "
                           f"Parent, dimensions and fade checked. {detail}")
                continue
            if path in verified_controls and verified_controls[path][0]=="label":
                writes = verified_controls[path][1]
                report[i] = (f"Supported\tControl\t{path}\tPrivate startup label under {children[path][0]}. "
                             f"Localized caption captured for active seats, {writes} text writes. No writeout.")
                continue
            if path in verified_controls:
                report[i] = (f"Supported\tControl\t{path}\tPrivate startup button under {children[path][0]}. "
                             "Immutable constructor, parent and per-player enabled and visible flags checked.")
                continue
            report[i] = Candidate(
                Origin.REBUILD_CHILD, path, f"Recreate under {children[path][0]}, verify parent. "
                "Standard enabled and visible flags checked per player. Unobserved template properties excluded.")
        elif kind == "Dialog" and path in private and flag_panels.get(path) and proven_children.issuperset(flag_panels[path]):
            report[i] = (f"Supported\tDialog\t{path}\tPrivate startup window with {len(flag_panels[path])} controls. "
                         "Stable constructor, visibility, background and complete child ownership.")
        elif kind == "Dialog" and path in eligible and path in builders and reason == "Existing window":
            report[i] = (f"Partial\tDialog\t{path}\tWindow constructor available. "
                         "Only observed properties and tracked children can be replayed.")


def describe_live_controls(report, owners, kinds, displaced):
    """Explain recovery limits without changing code generation or verdicts."""
    for i, row in enumerate(report):
        parts = row.split("\t", 3)
        if len(parts) != 4 or parts[:2] != ["Partial", "Control"] or parts[3] != "Existing control":
            continue
        path = parts[2]
        if path not in owners:
            continue
        parent = owners[path]
        if path in kinds:
            label = "controls by index" if kinds[path].startswith("UMSF48_Cell") else kinds[path]
            detail = f"Recreate {label} under {parent}. "
            if kinds[path] == "c_triggerControlTypeLabel":
                detail += "Writeout settings tracked. Animated text may restart from the first character. "
            if path in displaced:
                detail += f"Track visible predecessors at {displaced[path]} assignments. "
            detail += "Only observed properties are replayed. Event bindings require separate verification."
        else:
            detail = f"Check parent {parent} on surviving handles. No independent control constructor proven."
        report[i] = ("\t".join(parts[:3] + [detail]) if path in kinds else
                     Candidate(Origin.LIVE_CHILD, path, detail))


def describe_player_images(report, pairs, effects):
    """Report a certified pair together. Preserve more specific limitations."""
    rows = {line: i for i, line in enumerate(report)}
    for panel, (image, _) in pairs.items():
        window = rows.get(f"Partial\tDialog\t{panel}\tExisting window")
        child = rows.get(f"Partial\tControl\t{image}\tExisting control")
        if window is None or child is None:
            continue
        writes = effects[panel]
        report[window] = (f"Supported\tDialog\t{panel}\tPlayer window with private image {image}. "
                          "Startup cursor, construction phase, geometry, background and visibility checked.")
        report[child] = (f"Supported\tControl\t{image}\tRaw image under {panel}. "
                         "Seat ownership, dimensions, flags and artwork journal checked.")
        report.append(f"PlayerImageWrites\t{panel}\t{image}\t{','.join(writes)}")
        if "DialogControlFadeTransparency" in writes:
            report.append(f"Estimated\tControl.Fade\t{image}\tInterpolated transparency. Saved target and remaining time checked.")


def describe_registered_widgets(report):
    """Distinguish source fields from the individual slots emitted for them."""
    from collections import Counter

    describe_panel_rows(report)
    prefix = "AST registered instances."
    fields = {}
    routes = Counter()
    cells = Counter()
    borrowed = {}
    panels = {}
    for i, line in enumerate(report):
        parts = line.split("\t", 3)
        if len(parts) != 4:
            continue
        status, kind, path, detail = parts
        if status == "Partial" and detail.startswith(prefix):
            fields[kind, path] = i
        elif status == "WidgetPreflight":
            routes[kind, path] += 1
        elif status == "PanelRepair49":
            panels[kind,path] = detail.split("\t")[0]
        elif status == "BorrowedReplay49":
            borrowed[kind,path] = detail
        elif status == "ObservedCell48":
            cells[kind, path] += 1

    # Only the trailing literal index is expanded by the scalar factory.
    # Do not merge unrelated member arrays or multi-dimensional indices.
    for table in (routes, cells):
        for (kind, path), count in list(table.items()):
            base, sep, index = path.rpartition("[")
            if sep and index.endswith("]") and index[:-1].isdecimal():
                table[kind, base+"[i0]"] += count
    for (kind, path), i in fields.items():
        count = routes[kind, path]
        live = cells[kind, path]
        if count:
            reason = f"Reconstruction routes: {count}. Properties outside the journal remain unverified."
            if live:
                reason += f" {live} additional live-only slots."
        else:
            reason = "No reconstruction route. Restore requires a surviving registered instance."
            if (kind,path) in panels:
                reason = (f"Template child repair under a surviving panel {panels[kind,path]}. "
                          "Sibling order and parent recreation remain unverified.")
            if (kind,path) in borrowed:
                reason = (f"Worker binding recreated with {borrowed[kind,path]}. "
                          "Independent child reconstruction remains unverified.")
        report[i] = f"Partial\t{kind}\t{path}\t{prefix} {reason}"


def describe_panel_rows(report):
    """Report a group only when every template uses the same guarded transfer."""
    grids = [row.split("\t") for row in report if row.startswith("PanelRows50\t")]
    if not grids:
        return
    members = {row.split("\t")[2]:i for i,row in enumerate(report)
               if row.startswith("Partial\tControl\t") and "\tAST registered instances." in row}
    claims = {r.split("\t")[2] for r in report
              if r.startswith(("DirectClaim48\tControl\t", "BorrowedSlot48\tControl\t"))}
    shells = {r.split("\t")[4] for r in report if r.startswith("PanelShell50\t")}
    for _,_,root,children,workers,_ in grids:
        fields = [root,*children.split(",")]
        if root not in shells or not set(fields)<=members.keys() & claims:
            raise ValueError("Unbound members of managed panel "+root)
        for field in fields:
            i = members.pop(field)
            report[i] = (f"Supported\tControl\t{field}\tClosed template row. "
                         "Factory, generation, seat overrides, sibling order and anchors checked. "
                         "Localized text checked by presence. Fade interpolation approximate.")
