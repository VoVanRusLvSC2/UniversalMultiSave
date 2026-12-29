"""Rebind named children when a recurring window changes generation."""
from . import art_order
from ..native import core
from ..presentation import binding_key
from ..templates import galaxy


HISTORY_KINDS = frozenset({"c_triggerControlTypeButton", "c_triggerControlTypeLabel",
                           "c_triggerControlTypeCheckBox", "c_triggerControlTypeProgressBar"})


def render(plans, *, key_for=binding_key, constructors=None):
    """Reuse the chronological journal, including interleaved equal-priority peers."""
    children = {p: [(child, kind, key_for(child, "Control")) for child, kind in group]
                for p, group in plans.items()}
    return core.family_journal(art_order.members(plans, key_for, constructors), children)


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
