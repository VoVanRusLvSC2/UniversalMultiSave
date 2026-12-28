"""Link non-retiring native panels to the same geometry journal as stock UI."""
import json
from collections import Counter

from ..frontend.query_cache import RecoveryQueries
from ..frontend.recovery_ast import SDK, _parser_input, _sdk_chunks, index
from ..templates import galaxy


def bind(source, graph, links, triggers, includes, report, lines, panels, positioned, signature):
    parents = graph.fixed_windows
    pending = {row.split("\t")[2]:i for i,row in enumerate(report)
               if row.startswith("Partial\tControl\t") and "No independent control constructor" in row}
    candidates = {f for f in pending if f not in positioned and "[" not in f
                  and links.get(f) in parents and f.split(".")[0] not in includes}
    if not candidates:
        return signature
    widgets = index(source)["widgets"]
    claims = Counter(row[0] for row in widgets["registrations"])
    # The startup certificate includes registration count and event kind.
    # A name alone cannot establish one-time initialization.
    callbacks = {}
    for row in report:
        if not row.startswith("Supported\ttrigger\t"):
            continue
        _, _, trigger, status = row.split("\t", 3)
        fn = triggers.get(trigger)
        if fn and status.startswith(f"Single startup binding {fn}, TriggerAddEventMapInit."):
            callbacks[fn] = trigger
    plans = {f:(helper,slot-1,fn,callbacks[fn])
             for f,helper,slot,_,_,_,fn in widgets["helperControls"]
             if f in candidates and claims[f]==1 and fn in callbacks and slot>0}
    if not plans:
        return signature
    bundle = "\n".join((*_sdk_chunks(),(SDK/"native_panels.js").read_text(encoding="utf-8")))
    query = RecoveryQueries(bundle, False).get("umsNativePanels")
    requests = []
    for field in sorted(plans):
        parent = links[field]
        certificate = parents[parent]
        _, _, callback, trigger = plans[field]
        preset = ""
        if isinstance(certificate, tuple) and tuple(certificate[0][:2]) == (callback, trigger):
            preset = certificate[1]
        requests.append([field, *plans[field], parent, preset])
    bound = []
    for field,writes,names in json.loads(query(_parser_input(source),json.dumps(requests))):
        if set(names).intersection(includes):
            continue
        maker,_,callback,trigger = plans[field]
        parent = links[field]
        panels[field] = ('""', True, "native")
        positioned.add(field)
        report[pending[field]] = (f"Supported\tControl\t{field}\tFixed native panel under {parent}. "
                                  "Type, parent, presence and mapped dimensions and offsets checked.")
        report.append(f"StockPosition\tControl\t{field}")
        report.append(f"NativePanel50\t{field}\t{parent}\t{maker}\t{callback}\t{trigger}\t{writes}")
        bound.append((field,parent,maker,callback,trigger))
    if not bound:
        return signature
    if not any("bool UMSF49_StockState(" in line for line in lines):
        lines.append(galaxy("StartupPosition48"))
    if not any("void UMSX_StockPosition47(" in line for line in lines):
        lines.append(galaxy("StockPosition"))
    lines.append(galaxy("NativePanel50"))
    return signature, "native-panel50", tuple(bound)
