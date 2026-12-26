"""Join per-branch assignments with independently reconstructed parent dialogs."""
from collections import Counter
from ..source import shape


def bind_branches(tree, fields, excluded, builders, dimensions, owners, raw, report, includes):
    facts = tree["widgets"]
    if tree["errors"] or facts.get("unknownRetirement", facts["all"]):
        return
    candidates = facts["branchFactories"]
    counts = Counter(item[0] for item in candidates)
    destinations = {shape(p): p for p, kind in fields.items()
                    if kind=="Control" and p not in excluded and p not in owners
                    and len(dimensions.get(p, ()))==1}
    for array, host, maker, helper, calls, effects in candidates:
        child = destinations.get(array)
        if not child or counts[array]!=1 or host not in builders or fields.get(host)!="Dialog":
            continue
        if host in facts["destroyed"] or host in facts["invalidWrites"] or host in excluded:
            continue
        if any(name in includes for name in (array[:-2], host, maker, helper)):
            continue
        # The parent builder must not also republish these cells.
        if helper in builders[host] or array[:-2] in builders[host]:
            continue
        native = "c_triggerControlType"+maker.removeprefix("libNtve_gf_CreateDialogItem")
        owners[child]=host
        raw[child]=native
        report.append(f"SplitChild48\tControl\t{child}\t{host}")
        report.append(f"BranchOwner49\tControl\t{child}\t{host}\t{helper}\t{calls}\t{maker}\t{','.join(effects)}")


def bind_order(facts, graph, report, rows, excluded):
    """Only specialize complete branch families with bounded bank slots."""
    from collections import defaultdict
    slots = {shape(p): (p, dims) for p, kind, dims in rows if kind == "Control"}
    owners = defaultdict(set)
    for entry in report:
        if entry.startswith("BranchOwner49\t"):
            _, _, field, parent, helper, *_ = entry.split("\t")
            owners[helper].add(field)
    groups = defaultdict(list)
    for helper, names, callback, start, count in facts.get("branchRuns", ()):
        groups[helper].append((names, callback, start, count))
    for helper, runs in groups.items():
        fields = [slots.get(n, ("", ()))[0] for names, *_ in runs for n in names]
        if (not fields or len(set(fields)) != len(fields) or set(fields) != owners[helper]
                or not set(fields) <= graph.built.keys() or set(fields) & excluded):
            continue
        parents = {(graph.built[p][1], graph.built[p][2]) for p in fields}
        if len(parents)!=1 or next(iter(parents))[1]!="Raw48":
            continue
        if any(len(slots[n][1])!=1 or not str(slots[n][1][0][1]).isdigit()
               or start+count>int(slots[n][1][0][1]) for names, _, start, count in runs for n in names):
            continue
        graph.branch_runs[helper] = [
            (callback, start, count, tuple(slots[n][0] for n in names))
            for names, callback, start, count in runs
        ]
        # These fields already passed stock property, owner and event checks.
        # Only discharge the outstanding sibling-order requirement.
        for i,row in enumerate(report):
            if (row.startswith("Partial\tControl\t") and row.split("\t")[2] in fields and
                    row.endswith(" Relative drawing order of factory siblings is unverified.")):
                report[i] = ("Supported"+row[len("Partial"):].split(" Relative drawing order")[0]
                             +" Ordered sibling suffix reconstruction.")
        for callback, start, count, members in graph.branch_runs[helper]:
            report.append("\t".join(("BranchRun49",helper,callback,str(start),str(count),*members)))


def ordered_repair(runs, built):
    """Append missing cells in publication order before the ordinary value pass."""
    from ..templates import galaxy
    from ..presentation import binding_key
    lines = ["    umsBranchRepair49=false;"]
    for callback, start, count, members in runs:
        lines.extend([f"    i0={start};", f"    while (i0<{start+count}) {{"])
        for path in members:
            kind, parent, _ = built[path]
            lines.append(galaxy("BranchCell49").replace("@field", path).replace("@kind", kind)
                         .replace("@parent", parent).replace("@key", binding_key(path, "Control")).rstrip())
        lines.extend(["        i0+=1;", "    }"])
    return lines
