"""Join bare map-init allocations to wait slots and private dialog retirement."""
from .ui_candidates import Origin, slots as candidate_slots
import json

from ..frontend.recovery_ast import _query, _parser_input
from ..parser.lexer import tokens, pairs
from ..presentation import binding_key
from ..templates import galaxy
from .dialogs import retirement


def compact(text):
    return "".join(t.text for t in tokens(text))


def worker_index(words, ends, packed=None):
    """Scan once per script. Most workers do not hold pending UI handles."""
    bodies = []
    for i, word in enumerate(words):
        if not word.startswith("UMSW_Run") or not word[8:].isdecimal() or words[i+1:i+4] != ["(", ")", "{"]:
            continue
        body = "".join(words[i+4:ends[i+3]])
        if "uwHandoffNew=" in body:
            bodies.append((word[8:], body))
    return bodies, packed if packed is not None else "".join(words)


def worker_proof(index, trigger, step, field, ctor):
    """Match the park inside its own worker, not a sibling with the same PC."""
    bodies, packed = index
    matches = []
    for owner, body in bodies:
        fragments = (
            f"uwHandoffNew={ctor};",
            f"if(uwPc=={step}){{uwHandoffNew=uwHandoff[uwSlot];uwHandoff[uwSlot]=0;",
            f"uwSlot=UMSW_Park({owner},{step},uwDelay,{trigger});",
            "uwHandoff[uwSlot]=uwHandoffNew;uwHandoffChild[uwSlot]=false;",
            "if(!UMSW_Sleep(uwSlot,uwDelay)){returntrue;}if(uwSlot>0){uwHandoff[uwSlot]=0;}",
            f"if(uwHandoffResume){{{field}=uwHandoffNew;uwHandoffResume=false;}}else{{{field}=DialogLastCreated();}}",
        )
        pos = 0
        for fragment in fragments:
            if body.count(fragment)!=1 or body.find(fragment)<pos:
                break
            pos = body.index(fragment)+len(fragment)
        else:
            matches.append(owner)
    if len(matches)!=1:
        return None
    owner = matches[0]
    case = (galaxy("StageHandoffCase").replace("@pc",str(step)).replace("@invalid","false")
            .replace("@child","false").replace("@create",ctor))
    stage = galaxy("StageHandoffOwner").replace("@owner",owner).replace("@cases",case)
    required = (compact(stage), f"if(owner=={owner}){{returnUMSW_StageUI{owner}(i,step);}}",
                compact(galaxy("StageHandoffLoad")))
    if all(packed.count(part)==1 for part in required):
        return owner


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
    stream = list(tokens(handoffs.worker_script))
    words, ends = [t.text for t in stream], pairs(stream)
    index = worker_index(words, ends)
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
        owner = worker_proof(index, trigger, step, field, ctor)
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
