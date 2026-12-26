"""Per-interval contracts for a single array holding several stock UI kinds."""
from collections import Counter, defaultdict

from .click_routes import indexed_path

from ..compiler.cell_ranges import selector
from ..source import shape


def covered(kind, maker, baseline, writes):
    from .graph_controls import covered_operations
    if kind == "ProgressBar":
        required = {"libNtve_gf_SetDialogItem"+op for op in ("MinimumValue","MaximumValue","CurrentValue")}
        if maker != "DialogControlCreate" or not required <= baseline:
            return False
        if not {"DialogControlSetPosition","DialogControlSetSize"} <= writes:
            return False
        allowed = covered_operations(kind, [maker], baseline)
        allowed |= baseline & {"libNtve_gf_SetDialogItemColor"}
    elif kind in {"Label","Button","Image"} and maker=="libNtve_gf_CreateDialogItem"+kind:
        allowed = covered_operations(kind, [maker], baseline)
    else:
        return False
    return writes <= allowed


def contracts(facts, path, effects):
    """Unknown indices apply to every interval. Never union property baselines."""
    name = shape(path)
    sites = {i for i,(ref,role,_) in enumerate(facts["widgetOwners"]) if ref==name and role=="Control"}
    limits = {i:(a,b) for i,a,b in facts["cellRanges"] if i in sites}
    native = {i:t for i,t,*_ in facts["rawControls"] if i in sites}
    initial = {i:(maker,set(writes),set(seed)) for i,maker,writes,seed in facts["slotEffects"] if i in sites}
    if not sites or not sites==limits.keys()==native.keys()==initial.keys():
        return []
    for key in ("cellRanges", "rawControls", "slotEffects"):
        if Counter(row[0] for row in facts[key] if row[0] in sites) != Counter(sites):
            return []
    if len(set(native.values()))<2 or effects[3]:
        return []
    records = []
    observed = set()
    named = [(idx,op) for ref,idx,op in facts["slotWrites"] if ref==name]
    for i in sorted(sites,key=limits.get):
        a,b = limits[i]
        maker, writes, baseline = initial[i]
        writes.update(op for idx,op in named if idx=="*" or a<=int(idx)<=b)
        kind = native[i].removeprefix("c_triggerControlType")
        if not covered(kind, maker, baseline, writes):
            return []
        observed.update(writes)
        records.append((str(a),str(b),native[i],maker,",".join(sorted(baseline)) or "-",",".join(sorted(writes)) or "-"))
    if observed!=set(effects[1]) or {r[3] for r in records}!=set(effects[0]):
        return []
    if any(idx!="*" and not any(a<=int(idx)<=b for a,b in limits.values()) for idx,_ in named):
        return []
    return records


def bind(facts, path, parent, native, effects, report, graph, routes):
    if native != selector(path)+"(i0)" or any((path,fn) not in routes for fn in effects[2]):
        return False
    records = contracts(facts, path, effects)
    expected = [tuple(row.split("\t")[3:]) for row in report if row.startswith("CellRange48\tControl\t"+path+"\t")]
    if not records or expected!=[r[:3] for r in records]:
        return False
    # One direct test in a callback cannot certify its other, indirect branches.
    wanted = Counter((fn, target, alias) for fn, target, alias in facts["localClicks"]
                     if indexed_path(target) == path)
    for (fn, target, alias), count in sorted(wanted.items()):
        slot = target.rsplit("[", 1)[-1].rstrip("]")
        if slot.isdecimal() and not any(int(lo)<=int(slot)<=int(hi) for lo,hi,*_ in records):
            return False
    if wanted != local_routes(report, path):
        return False
    graph.built[path] = native, parent, "Raw48"
    for (fn, target, alias), count in sorted(wanted.items()):
        report.append(f"SlotClick50\tControl\t{path}\t{fn}\t{target}\t{count}\t{alias}")
    for record in records:
        report.append("\t".join(("SlotEffects50","Control",path,*record)))
    for fn in effects[2]:
        report.append(f"BuilderEvent49\tControl\t{path}\t{fn}")
    report.append("\t".join(("BuilderControl49","Control",path,parent,native,"Raw48",",".join(effects[1]) or "constructor")))
    return True


def local_routes(rows, path):
    routes = Counter()
    for row in rows:
        if row.startswith("LocalClick49\tControl\t"+path+"\t"):
            _, _, _, _, fn, target, count, alias = row.split("\t")
            routes[fn, target, alias] += int(count)
    return routes


def verify(rows, built):
    """Match the property proof to every range of the verified packed selector."""
    expected = defaultdict(list)
    proofs = defaultdict(list)
    clicks = defaultdict(Counter)
    for row in rows:
        if row.startswith("SlotClick50\t"):
            _,role,path,fn,target,count,alias = row.split("\t")
            if role!="Control" or indexed_path(target)!=path or int(count)<1:
                raise ValueError("Invalid mixed click contract "+path)
            clicks[path][fn,target,alias] += int(count)
        if row.startswith("CellRange48\tControl\t"):
            _,_,path,*interval = row.split("\t")
            expected[path].append(interval)
        if row.startswith("SlotEffects50\t"):
            _,role,path,lo,hi,native,maker,seeds,writes = row.split("\t")
            baseline = set(seeds.split(",")) - {"-"}
            operations = set(writes.split(",")) - {"-"}
            if (role!="Control" or not baseline<=operations or
                    not covered(native.removeprefix("c_triggerControlType"),maker,baseline,operations)):
                raise ValueError("Invalid mixed property contract "+path)
            proofs[path].append(([lo,hi,native],operations))
    result = set()
    for _,_,path,parent,native,codec,effects in built:
        if native!=selector(path)+"(i0)":
            continue
        if clicks.pop(path,Counter()) != local_routes(rows,path):
            raise ValueError("Missing mixed click evidence "+path)
        records = proofs.pop(path,[])
        writes = set().union(*(ops for _,ops in records))
        if (codec!="Raw48" or not records or expected[path]!=[r for r,_ in records] or
                f"LiveControl48\tControl\t{path}\t{parent}\t{native}" not in rows or
                writes!=(set(effects.split(","))-{"constructor"})):
            raise ValueError("Missing or inconsistent slot effects "+path)
        result.add(path)
    if proofs or clicks:
        raise ValueError("Orphan mixed property contract")
    return result
