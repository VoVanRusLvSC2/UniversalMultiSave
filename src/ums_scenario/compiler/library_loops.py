"""Move a closed asynchronous dispatch and all of its stops as one unit."""

from collections import Counter
from ..analysis.library_loops import dispatch_sites
from ..parser.lexer import tokens
from ..templates import galaxy
from .custom import action_body
from .frames import MAX_OWNERS


def lower(workers, code, source, first, candidates, compile_worker, report):
    declarations, install, callbacks = [], [], []
    next_id = max(first, max(workers, default=0)+1)
    for handle, plan in sorted(candidates.items()):
        plan.owner = 0
        owner = next_id
        try:
            if owner > MAX_OWNERS:
                raise ValueError("no worker IDs left")
            if any(t.text == handle for t in tokens(code)):
                raise ValueError("possible remaining native caller")
            patches = {}
            sites = Counter()
            for other, (_, text, _, _) in workers.items():
                if handle not in text:
                    continue
                calls = dispatch_sites(text, handle)
                sites.update(name for _, name in calls)
                for pos, _ in reversed(sorted(calls)):
                    if not text.startswith(handle, pos):
                        raise ValueError("dispatch span mismatch")
                    text = text[:pos] + f"UMSW_Library{owner}()" + text[pos+len(handle):]
                patches[other] = text
            if sites != plan.uses:
                raise ValueError("not all starts and stops were lowered")
            _, body, checks = action_body(plan.fn)
            if checks:
                raise ValueError("callback condition requires the original thread")
            worker, steps, widths = compile_worker(f"uwMap[{owner}]", body, owner, source, False)
            if not steps or set(widths) - {"int", "fixed", "bool", "string"}:
                raise ValueError("callback has nonportable local references")
            if "UMSW_Call(" in worker or len(worker.encode("utf8")) > 256*1024:
                raise ValueError("unsupported nested execution or worker size")
        except (ValueError, RecursionError) as exc:
            report.append(f"LibraryDispatchDeferred\t{handle}\t{exc}")
            continue
        for other, text in patches.items():
            name, _, n, fields = workers[other]
            workers[other] = name, text, n, fields
        workers[owner] = f"uwMap[{owner}]", worker, steps, widths
        declarations.append(f"trigger UMSW_Library{owner}();")
        install.append(f"    UMSW_Library{owner}();")
        callbacks.append(galaxy("LibraryWorker").replace("@owner", str(owner)).replace("@source", handle))
        report.append(f"LibraryDispatch\t{steps}\t{handle}\towner {owner}, "
                      f"{sites['TriggerExecute']} starts, {sites['TriggerStop']} stops, {widths}")
        plan.owner = owner
        next_id += 1
    return declarations, install, callbacks
