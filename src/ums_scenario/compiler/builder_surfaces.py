"""Reuse the dialog registry for scalar UI builders with incomplete lifetimes."""
from ..presentation import binding_key
from ..templates import galaxy


def _bind_one(graph, path, report, lines, checks):
    if not graph.builder_surfaces:
        if not any("bool UMSF49_WindowRecord(" in line for line in lines):
            lines.append(galaxy("WindowGraph49"))
        lines.append(galaxy("BuilderSurface50"))
    key = binding_key(path, "Dialog")
    graph.builder_surfaces.add(path)
    checks.append(f'    if (!UMSF50_BuilderSurface("{key}",0,true)) {{ return false; }}')
    report.append(f"BuilderSurface50\tDialog\t{path}\t{key}")


def bind(graph, rows, builders, report, lines, checks):
    pending = {line.split("\t")[2] for line in report
               if line.startswith("Partial\tDialog\t") and line.endswith("\tUI-only builder and live controls")}
    claimed = graph.windows.keys() | graph.fixed_windows.keys() | graph.private_windows.keys()
    for path,kind,dims in rows:
        if kind!="Dialog" or dims or path not in builders or path not in pending or path in claimed:
            continue
        _bind_one(graph, path, report, lines, checks)


def bind_isolated(graph, rows, builders, report, lines, checks, reserved):
    """Late join: isolation analysis precedes projection of scalar builders.

    Conditional and private families own their own replay rules. Remaining
    isolated builders still need their saved layout and visibility checked.
    """
    pending = {line.split("\t")[2] for line in report
               if line.startswith("Partial\tDialog\t") and
               line.endswith("\tAST isolated UI lifetime, live properties only")}
    claimed = (graph.windows.keys() | graph.fixed_windows.keys() | graph.private_windows.keys()
               | graph.builder_surfaces | reserved)
    for path, kind, dims in rows:
        if kind != "Dialog" or dims or path not in pending or path not in builders or path in claimed:
            continue
        _bind_one(graph, path, report, lines, checks)
        report.append(f"IsolatedBuilder50\tDialog\t{path}\t{binding_key(path, 'Dialog')}")


def bind_conditional(candidates, graph, private, children, includes, report, triggers, lines, checks, *, retained=None, builders=()):
    """Certify a closed optional family only after the child graph is final."""
    from .dialogs import retirement

    certified = {}
    supported = {r.split("\t")[2] for r in report if r.startswith("Supported\tControl\t")}
    # A range has a complete current-generation codec. Its final verdict
    # additionally depends on preserving all previous generations.
    supported.update(r.split("\t")[2] for r in report if r.startswith("RefreshMeter50\tControl\t"))
    for path, candidate in sorted({**(retained or {}), **candidates}.items()):
        callback,trigger,members,*origin = candidate
        observed = origin == ["presence"]
        recurring = path not in candidates
        row=f"Partial\tDialog\t{path}\tUI-only builder and live controls"
        isolated = path not in graph.builder_surfaces
        if isolated:
            # The live-owner pass can identify this declaration before the
            # dialog builder is seen. Require both the actual constructor and
            # the full family proof before switching on the surface checks.
            row=f"Partial\tDialog\t{path}\tAST isolated UI lifetime, live properties only"
            if ((recurring and not observed) or path not in builders or "[" in path or path in graph.windows
                    or path in graph.fixed_windows or path in graph.private_windows):
                continue
        if report.count(row)!=1 or path in private or not members:
            continue
        if includes.intersection({callback,trigger,path,*members,"libNtve_gf_SetDialogItemColor"}):
            continue
        startup = f"Supported\ttrigger\t{trigger}\tSingle startup binding {callback}, TriggerAddEventMapInit."
        scroll = not recurring and bool(origin)
        if scroll:
            if len(origin)!=2 or len(members)!=1 or includes.intersection(origin):
                continue
            worker, action = origin
            proof = graph.scroll_labels.get(members[0])
            owned = f"Supported\ttrigger\t{worker}\tSingle startup binding {action}, no subscriptions."
            if (not proof or proof[:2]!=(path,action) or triggers.get(worker)!=action or
                    not any(r.startswith(owned) for r in report)):
                continue
        if recurring:
            if trigger<1 or "UMSL47_HideDialog" in includes:
                continue
        elif triggers.get(trigger)!=callback or not any(r.startswith(startup) for r in report):
            continue
        if (len(members)!=len(set(members)) or not set(members)<=supported or
                set(members)!={c for c,(parent,_) in children.items() if parent==path} or
                any(graph.built.get(c, (None,))[1:]!=(path,"Child") for c in members)):
            continue
        if not retirement(lines,report,{path:members},children,includes):
            continue
        if isolated:
            _bind_one(graph, path, report, lines, checks)
        if not certified:
            lines.append(galaxy("ConditionalChild50"))
        private.add(path)
        graph.conditional_children[path]=tuple(members)
        key=binding_key(path,"Dialog")
        for child in members:
            slot=binding_key(child,"Control")
            checks.append(f'    if (!UMSF50_ConditionalChild("{key}","{slot}")) {{ return false; }}')
        certified[path]=(callback,trigger,members)
        if recurring:
            # Closed ownership proves absence rollback. The number of
            # previous allocations is independent and still unverified.
            report[report.index(row)]=(f"Partial\tDialog\t{path}\tRetained dialog. Future family retirement checked. "
                                       "Previous instance history unverified.")
            tag = "PresenceWindow50" if observed else "RetainedWindow50"
            report.append(f"{tag}\tDialog\t{path}\t{callback}\t{trigger}\t{','.join(members)}")
            continue
        report[report.index(row)]=(f"Supported\tDialog\t{path}\tConditional startup dialog. Explicit absence, "
                                   "ordered children, trigger ownership and mapped visibility checked.")
        if scroll:
            report.append(f"ScrollWindow50\t{path}\t{members[0]}\t{trigger}\t{worker}\t{action}")
        report.append(f"ConditionalWindow50\tDialog\t{path}\t{callback}\t{trigger}\t{','.join(members)}")
    return certified
