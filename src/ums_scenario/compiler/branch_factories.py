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
