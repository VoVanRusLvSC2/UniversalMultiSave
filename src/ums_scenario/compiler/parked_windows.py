"""Join bare map-init allocations to wait slots and private dialog retirement."""
from .ui_candidates import Origin, slots as candidate_slots
import json

from ..frontend.recovery_ast import _query, _parser_input
from ..native import core
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy
from .dialogs import retirement


def compact(text):
    return "".join(t.text for t in tokens(text))


def bind(source, graph, builders, private, includes, triggers, handoffs, report, lines, checks):
    if not handoffs or not handoffs.worker_script or "uwHandoffNew" not in handoffs.worker_script:
        return []
    fields = sorted(f for f in graph.builder_surfaces if f.isidentifier() and f not in private
                    and f in handoffs.worker_script)
    if not fields or includes.intersection({"DialogCreate","DialogSetVisible","Wait","c_invalidDialogId"}):
        return []
    sites = json.loads(_query("umsParkedWindows",_parser_input(source),json.dumps(fields)))
    if not sites:
        return []
    questions = []
    eligible = []
    plans = []
    pending_windows = candidate_slots(report, Origin.BUILDER)
    for field, callback, step, raw in sites:
        ctor = compact(raw)
        recipe = ctor+";"+field+"=DialogLastCreated();"
        slot = pending_windows.get(field)
        if slot is None or compact(builders[field])!=recipe or callback in includes:
            continue
        owners = [name for name, fn in triggers.items() if fn==callback]
        if len(owners)!=1:
            continue
        trigger = owners[0]
        startup = f"Supported\ttrigger\t{trigger}\tSingle startup binding {callback}, TriggerAddEventMapInit."
        if trigger in includes or not any(r.startswith(startup) for r in report):
            continue
        questions.append((trigger, str(step), field, ctor))
        eligible.append((field, trigger, callback, str(step), ctor, slot))

    owners = core.parked_workers(handoffs.worker_script, questions)
    for (field, trigger, callback, step, ctor, slot), owner in zip(eligible, owners, strict=True):
        if not owner or not retirement(lines,report,{field:[]},{},includes):
            continue
        private.add(field)
        graph.parked_windows.add(field)
        key = binding_key(field,"Dialog")
        if not plans:
            lines.append(galaxy("ParkedLife50"))
        checks.append(f'    if (!UMSF50_ParkedLife("{key}")) {{ return false; }}')
        plans.append((field,trigger,callback,owner,str(step),ctor))
        report.append("ParkedWindow50\tDialog\t"+"\t".join(plans[-1]))
        report[slot] = (f"Supported\tDialog\t{field}\tParked startup window. "
                                    "Pending constructor, private retirement and visibility checked.")
    return plans
