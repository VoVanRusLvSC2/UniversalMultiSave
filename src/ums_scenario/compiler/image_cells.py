"""Associate fixed array cells with checked, wait-separated image constructors."""
from collections import Counter, defaultdict
import json

from ..frontend.recovery_ast import _parser_input, _worker_parser
from ..frontend.calls import calls
from ..presentation import binding_key
from ..templates import galaxy


def candidates(staged, triggers, builders):
    found = defaultdict(list)
    for owner, cases in staged.staged_images.items():
        trigger, edges = staged[owner]
        callback = triggers.get(trigger)
        steps, slots = staged.frames[owner]
        if not callback or len(edges) != len(steps):
            continue
        by_step = dict(zip(steps, edges))
        for case in cases:
            if not case.child or len(case.indices) != 1:
                continue
            slot, size, cell = case.indices[0]
            target, child = by_step[case.step]
            name, _, suffix = target.partition("[")
            selector = suffix.removesuffix("]").strip()
            if (not child or not name.isidentifier() or not selector.isidentifier()
                    or slots.get(selector) != slot or cell is None or int(cell) >= int(size)):
                continue
            factory = next(calls(case.constructor))
            if (factory.name != "DialogControlCreate" or len(factory.args) != 2
                    or factory.args[1] != "c_triggerControlTypeImage"):
                continue
            parent = factory.args[0]
            if parent not in builders or not parent.isidentifier() or (parent, False) not in edges:
                continue
            found[name].append((callback, selector, cell, parent, owner, case.step, size))
    return found


def bind(source, scripts, triggers, builders, rows, report, excluded, conflicts=()):
    staged = scripts.staged_bindings
    if not getattr(staged, "staged_images", None):
        return {}
    found = candidates(staged, triggers, builders)
    if not found:
        return {}
    vm, _ = _worker_parser()
    uses = json.loads(vm.get("umsImageCellUses")(_parser_input(source), json.dumps(sorted(found))))
    arrays = {p: str(d[0][1]) for p, kind, d in rows if kind == "Control" and len(d) == 1}
    partial = {line.split("\t")[2] for line in report
               if line.startswith("Partial\tControl\t") and line.endswith("\tExisting control")}
    result = {}
    for name, writers in uses:
        path = name + "[i0]"
        if path not in partial or path in excluded or name in scripts.include_names or name in conflicts:
            continue
        records = found[name]
        if (Counter(map(tuple, writers)) != Counter(r[:2] for r in records)
                or len({r[2] for r in records}) != len(records)
                or any(r[-1] != arrays.get(path) or r[3] in scripts.include_names or r[3] in conflicts for r in records)):
            continue
        result[path] = tuple(sorted((int(cell), parent) for _, _, cell, parent, *_ in records))
        for _, _, cell, parent, owner, step, _ in records:
            report.append(f"ImageCell50\tControl\t{path}\t{cell}\t{parent}\t{owner}\t{step}")
    return result


def closed_arrays(source, graph, scripts, triggers, callbacks, rows, report):
    """Require one checked startup sequence per cell and no escaping window."""
    entries = [r.split("\t") for r in report]
    supported = {r[2] for r in entries if r[:2]==["Supported","Control"]}
    owners = {(r[2],r[4]): int(r[5]) for r in entries if r[0]=="ImageCell50"}
    sizes = {path:int(dims[0][1]) for path,_,dims in rows if path in graph.image_cells}
    candidates = []
    for path, cells in graph.image_cells.items():
        hosts = []
        for _, parent in cells:
            siblings = graph.image_sequences.get(parent, ())
            owner = owners[path,parent]
            trigger = scripts.staged_bindings[owner][0]
            callback = triggers.get(trigger)
            if (path not in siblings or not (set(siblings)-{path}).issubset(supported)
                    or callback not in callbacks or parent in scripts.include_names):
                break
            hosts.append((parent,callback))
        if len(hosts)==len(cells) and len({p for p,_ in hosts})==len(hosts):
            candidates.append((path[:-4], (sizes[path], hosts)))
    if not candidates:
        return {}
    vm, _ = _worker_parser()
    defaults = json.loads(vm.get("umsImageCellDefaults")(_parser_input(source), json.dumps(candidates)))
    result = {}
    for name, empty in defaults:
        path = name+"[i0]"
        row = f"Partial\tControl\t{path}\tExisting control"
        if report.count(row)!=1:
            continue
        result[path] = sizes[path], empty
        # The early cursor scan runs before the worker and sibling proofs.
        # Keep source locations, but resolve only the slots proved here.
        fixed = {str(i) for i,_ in graph.image_cells[path]}
        for index, parts in enumerate(entries):
            if parts[:3]==["PendingControlSlot50","Control",path] and parts[3] in fixed:
                report[index] = "\t".join(["BoundControlSlot50", *parts[1:5],
                                          "Fixed destination verified against the staged worker."])
        report[report.index(row)] = (f"Supported\tControl\t{path}\tStaged image array. "
            "Fixed writers, unused slots, parent, sibling order, seat properties and resumed assignments checked.")
        report.append(f"ImageArray50\tControl\t{path}\t{sizes[path]}\t{empty}")
        report.append(f"Estimated\tControl.Fade\t{path}\tFade target and time checked. Interpolation approximate.")
    return result


def idle_guard(cells, path, value, empty, save):
    return (galaxy("ImageUnused50").strip()
            .replace("@unused"," && ".join(f"i0!={i}" for i,_ in cells))
            .replace("@image",value).replace("@empty",empty)
            .replace("@error","UMS.Block" if save else "UMS.VerifyError")
            .replace("@key",binding_key(path,"Control")).replace("@result","" if save else " false"))


def emit(cells, path, value, save, stmt, output, defaults=None):
    if defaults and save:
        size, empty = defaults
        check = idle_guard(cells, path, value, empty, False)
        output.stock_checks.append(f"    i0=0; while (i0<{size}) {{ {check} i0+=1; }}")
    for cell, parent in cells:
        key = binding_key(path, "Control") + "_" + str(cell)
        actual = path.replace("[i0]", f"[{cell}]")
        if save:
            output.checks.append(f'        if (!UMSF50_CellRecord("{key}","{binding_key(parent, "Dialog")}")) {{ return false; }}')
            output.stock_checks.append(f'    if (!UMSF50_CellCheck("{key}",{actual},{parent})) {{ return false; }}')
        action = galaxy("ImageCellAction50").splitlines()[0 if save else 1]
        stmt = (action.replace("@cell",str(cell)).replace("@image",value)
                .replace("@window",parent) + " " + stmt)
    if defaults and save:
        stmt = idle_guard(cells, path, value, defaults[1], True)+" "+stmt
    return stmt


def bind_sequences(graph, staged, report, checks):
    """Combine the worker's parked instructions with checked scalar siblings."""
    entries = [line.split("\t") for line in report]
    siblings = {(owner, step): (name, parent) for tag, _, name, parent, _, owner, step, *_ in
                (r for r in entries if r[0]=="StagedChild49")}
    parents = Counter(r[4] for r in entries if r[0]=="ImageCell50")
    sequences = {}
    for _, _, path, cell, parent, owner, step in (r for r in entries if r[0]=="ImageCell50"):
        if parents[parent]!=1 or path not in graph.image_cells:
            continue
        _, edges = staged[int(owner)]
        steps, _ = staged.frames[int(owner)]
        if (len(steps)!=len(edges) or len(steps)<3 or edges[0]!=(parent, False)
                or sorted(set(steps))!=list(steps)):
            continue
        members = []
        for pc, (name, child) in zip(steps[1:], edges[1:]):
            if child is not True:
                break
            if str(pc)==step:
                members.append(path)
            elif (siblings.get((owner,str(pc)))==(name,parent) and name not in graph.edges
                    and name not in graph.image_cells and "[" not in name):
                members.append(name)
            else:
                break
        if len(members)!=len(edges)-1 or path not in members or len(set(members))!=len(members):
            continue
        sequences[parent] = tuple(members)
        report.append(f"ImageOrder50\tDialog\t{parent}\t{owner}\t{','.join(members)}")
        keys = [binding_key(member,"Control")+("_"+cell if member==path else "") for member in members]
        for earlier, later in zip(keys,keys[1:]):
            checks.append(f'    if (!UMSF50_CellOrder("{earlier}","{later}")) {{ return false; }}')
    return sequences


def order_rows(rows, sequences):
    """Move only participating controls, sharing one loop between window families."""
    from graphlib import TopologicalSorter

    dependencies = TopologicalSorter()
    for members in sequences.values():
        for earlier, later in zip(members, members[1:]):
            dependencies.add(later, earlier)
    rank = {name:i for i,name in enumerate(dependencies.static_order())}
    positions = [i for i,row in enumerate(rows) if row[0] in rank]
    if {rows[i][0] for i in positions}!=rank.keys() or len(positions)!=len(rank):
        raise ValueError("Incomplete staged image sequence")
    result = list(rows)
    for position, row in zip(positions, sorted((rows[i] for i in positions),key=lambda r:rank[r[0]])):
        result[position] = row
    return result


def bind_windows(source, graph, scripts, triggers, private, children, report, lines):
    """Retire only the concrete slot owned by each staged window."""
    from .dialogs import retirement

    plans = {}
    slots = {}
    entries = [r.split("\t") for r in report if r.startswith("ImageCell50\t")]
    for _, _, path, cell, parent, owner, _ in entries:
        if path not in graph.image_defaults or parent in private or parent in graph.windows:
            continue
        members = graph.image_sequences[parent]
        others = [m for m in members if m != path]
        if not others or any(m not in children or children[m][0]!=parent for m in others):
            continue
        if f"Partial\tDialog\t{parent}\tUI-only builder and live controls" not in report:
            continue
        trigger = scripts.staged_bindings[int(owner)][0]
        plans[parent] = triggers[trigger], members
        slots[parent] = path, cell
    if not plans:
        return
    vm, _ = _worker_parser()
    eligible = vm.get("umsImageWindowOwners")(_parser_input(source), json.dumps(sorted(plans.items())))
    for parent in sorted(json.loads(eligible)):
        path, cell = slots[parent]
        concrete = path.replace("[i0]", f"[{cell}]")
        members = tuple(concrete if m==path else m for m in plans[parent][1])
        keys = {concrete: binding_key(path, "Control")+"_"+cell}
        if not retirement(lines, report, {parent: members}, members, scripts.include_names, cell_keys=keys):
            continue
        private.add(parent)
        graph.image_windows.add(parent)
        # CellRecord and CellOrder already check the array slot independently.
        siblings = tuple(m for m in members if m!=concrete)
        graph.private_windows[parent] = siblings
        row = f"Partial\tDialog\t{parent}\tUI-only builder and live controls"
        report[report.index(row)] = (f"Supported\tDialog\t{parent}\tPrivate window with staged child. "
                                     "Shared image slot, sibling order, visibility and lifetime checked.")
        report.append(f"PrivateWindow49\tDialog\t{parent}\t{','.join(siblings)}")
        report.append(f"ImageWindow50\tDialog\t{parent}\t{path}\t{cell}")
