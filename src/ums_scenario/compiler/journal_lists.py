"""Join a single startup builder to the per-viewer list journal."""
import json

from ..frontend.recovery_ast import _parser_input, _query
from ..presentation import binding_key
from ..templates import galaxy
from .dialogs import retirement


def bind(source, graph, private, links, children, raw, includes, startup, report, lines, checks, stock_checks):
    inputs = {r.split("\t")[2]: r.split("\t")[3] for r in report
              if r.startswith("WindowInputs50\tDialog\t")}
    pending = {r.split("\t")[2]: i for i, r in enumerate(report)
               if r.startswith(("Partial\tControl\t", "Partial\tDialog\t"))}
    candidates = []
    owners = dict(links)
    for child, (parent, _) in children.items():
        if child not in owners:
            owners[child] = parent
    for child, parent in owners.items():
        if (parent not in graph.builder_surfaces or parent not in inputs or parent in private
                or parent not in pending or child not in pending or child in raw
                or "[" in parent + child
                or not ("No independent control constructor" in report[pending[child]]
                        or (child in children and "Recreate under " in report[pending[child]]))
                or not report[pending[parent]].endswith("\tUI-only builder and live controls")):
            continue
        if includes.intersection({inputs[parent], parent.split(".")[0], child.split(".")[0]}):
            continue
        candidates.append([parent, child, inputs[parent]])
    if not candidates or not startup:
        return []
    accepted = []
    facts = json.loads(_query("umsJournalLists", _parser_input(source), json.dumps(candidates)))
    for parent, child, builder, callback, kind, writers in facts:
        if callback not in startup or parent in private or includes.intersection([kind, *writers]):
            continue
        if not any("void UMSL47_ForgetControl(" in line for line in lines):
            lines.append(galaxy("ForgetControl"))
        if not retirement(lines, report, {parent:[child]}, {child:(parent, None)}, includes):
            continue
        if not accepted:
            for marker, template in (("void UMSX_StockPosition47(", "StockPosition"),
                                     ("bool UMSF49_Built(", "GraphControl49"),
                                     ("void UMSF50_ListCapture(", "RegisteredList50")):
                if not any(marker in line for line in lines):
                    lines.append(galaxy(template))
            lines.append(galaxy("JournalList50"))
        private.add(parent)
        owner = binding_key(parent, "Dialog")
        key = binding_key(child, "Control")
        call = f'UMSF50_JournalList("{owner}","{key}",{parent},{child},{kind},'
        graph.journal_lists[child] = call
        checks.append(f'    if (!{call}1)) {{ return false; }}')
        stock_checks.append(f'    if (!{call}2)) {{ return false; }}')
        plan = (parent, child, builder, callback, kind, ",".join(writers))
        accepted.append(plan)
        report.append("JournalList50\t" + "\t".join(plan))
        report[pending[parent]] = f"Supported\tDialog\t{parent}\tJournal window. Atomic child, lifetime and visibility checked."
        report[pending[child]] = f"Supported\tControl\t{child}\tJournal list. Per-seat rows, selection, layout and ownership checked."
    return sorted(accepted)
