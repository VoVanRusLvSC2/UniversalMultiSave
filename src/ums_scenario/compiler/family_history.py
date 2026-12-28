"""Rebind named children when a recurring window changes generation."""
from . import art_order
from ..presentation import binding_key
from ..templates import galaxy


HISTORY_KINDS = frozenset({"c_triggerControlTypeButton", "c_triggerControlTypeLabel",
                           "c_triggerControlTypeCheckBox", "c_triggerControlTypeProgressBar"})


def render(plans, *, key_for=binding_key, constructors=None):
    """Reuse the chronological journal, including interleaved equal-priority peers."""
    sections = {}
    for line in galaxy("FamilyMember50").splitlines():
        if line.startswith("@"):
            part = sections.setdefault(line, [])
        else:
            part.append(line)
    keep, records, trims = [], [], []
    for path, members in sorted(plans.items()):
        key = key_for(path, "Dialog")
        def section(name):
            return "\n".join(sections[name]).replace("@key",key).replace("@owner",path)
        pop, reads, seeds = [], [], []
        for i,(child,kind) in enumerate(members):
            def expand(name):
                return (section(name).replace("@field", child).replace("@kind", kind)
                        .replace("@child", key_for(child, "Control")).replace("@suffix", "_C"+str(i)))
            keep.append(expand("@keep"))
            pop.append(expand("@pop"))
            reads.append(expand("@check"))
            if kind=="c_triggerControlTypeProgressBar":
                seeds.append(expand("@seed"))
        records.append(section("@family").replace("        // @members","\n".join(reads))
                       .replace("    // @seeds","\n".join(seeds)))
        # Growth goes through the shared sequence, never a per-window loop.
        trim = galaxy("ArtPrepare49").split("    while (count<target)",1)[0]
        trim = trim.replace("        @owner=previous;", "        @owner=previous;\n"+"\n".join(pop))
        trims.append(trim.replace("@key",key).replace("@owner",path)+"    return count==target;\n}")
    before, after = galaxy("FamilyHistory50").split("bool UMSF50_FamilyHistory(",1)
    return [art_order.history(plans,families=True),before.replace("    // @keep","\n".join(keep)),
            *trims,art_order.order(plans,families=True,key_for=key_for,constructors=constructors),
            "bool UMSF50_FamilyHistory("+after.replace("    // @families","\n".join(records))]


def bind(graph, certified, retained, handoffs, report, lines, checks, builders):
    if not handoffs or graph.art_history or not retained:
        return
    plans = {}
    for path,(_,marker,members) in certified.items():
        if path not in retained or not isinstance(marker,int):
            continue
        kinds = [(child,graph.built[child][0]) for child in members]
        if all(kind in HISTORY_KINDS for _,kind in kinds):
            plans[path] = kinds
    if not handoffs.bind_families(plans):
        return
    if not any("bool UMSF49_FixedSurface(" in line for line in lines):
        lines.append(galaxy("FixedWindow49"))
    lines.extend(render(plans))
    graph.family_history = True
    checks.append("    if (!UMSF50_FamilyHistory(1)) { return false; }")
    from ..verification.window_art import describe
    recipes = {}
    for path, members in sorted(plans.items()):
        for name, kind in members:
            if kind=="c_triggerControlTypeProgressBar":
                old=f"Partial\tControl\t{name}\tMeter properties checked. Generation history pending."
                report[report.index(old)] = (f"Supported\tControl\t{name}\tRetained progress range. "
                                             "Generation, mapped range, value, tint and tooltip presence checked.")
        recipes[path]=describe(path, builders[path])
        report.append(f"FamilyHistory50\tDialog\t{path}\t"+",".join(name for name,_ in members)
                      +"\t"+recipes[path])
        row=next(i for i,r in enumerate(report) if r.startswith(f"Partial\tDialog\t{path}\tRetained dialog."))
        report[row]=(f"Supported\tDialog\t{path}\tRetained family history. Explicit absence, ordered generations, "
                     "child identity, layout and mapped seat properties checked. Localized text by presence.")
    return sorted(plans.items()), sorted(recipes.items())
