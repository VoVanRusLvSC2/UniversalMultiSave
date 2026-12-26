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


def emit(cells, path, value, save, stmt, output):
    for cell, parent in cells:
        key = binding_key(path, "Control") + "_" + str(cell)
        actual = path.replace("[i0]", f"[{cell}]")
        if save:
            output.checks.append(f'        if (!UMSF50_CellRecord("{key}","{binding_key(parent, "Dialog")}")) {{ return false; }}')
            output.stock_checks.append(f'    if (!UMSF50_CellCheck("{key}",{actual},{parent})) {{ return false; }}')
        action = galaxy("ImageCellAction50").splitlines()[0 if save else 1]
        stmt = (action.replace("@cell",str(cell)).replace("@image",value)
                .replace("@window",parent) + " " + stmt)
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
