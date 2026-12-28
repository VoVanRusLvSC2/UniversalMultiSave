"""Join map-initialized array publications to typed bank slots."""
from functools import lru_cache
import json

from ..frontend.query_cache import RecoveryQueries
from ..frontend.recovery_ast import SDK, _parser_input, _sdk_chunks
from ..source import shape
from ..templates import galaxy


@lru_cache(maxsize=1)
def _bundle():
    return "\n".join((*_sdk_chunks(), (SDK / "startup_grids.js").read_text(encoding="utf-8")))


def discover(source, grids, includes):
    if not grids or "TriggerAddEventMapInit" not in source:
        return {}
    candidates = {shape(p):p for p in grids if p.split(".")[0].split("[")[0] not in includes}
    if not candidates:
        return {}
    query = RecoveryQueries(_bundle(), False).get("umsStartupGrids")
    plans = json.loads(query(_parser_input(source), json.dumps(sorted(candidates))))
    result = {}
    for key, (kind, sites, writes) in plans.items():
        if not sites or any(name in includes for site in sites for name in site) or set(writes) & includes:
            continue
        result[candidates[key]] = kind, sorted(sites), writes
    return result


def bind(graph, source, grids, includes, report, lines, signature, handoffs=None):
    plans = discover(source, grids, includes)
    if not plans:
        return signature
    lines.append(galaxy("StartupGrid50"))
    for path, (kind, sites, writes) in sorted(plans.items()):
        graph.grid_kinds[path] = kind
        details = json.dumps([sites,writes], separators=(",",":"))
        report.append(f"StartupGrid50\tControl\t{path}\t{kind}\t{details}")
    # Missing presence keys are never read as old empty cells.
    from .grid_publications import bind as publish
    history = publish(source, handoffs, plans, lines, report)
    signature = signature, "startup-grid50", sorted(plans.items())
    if history:
        graph.grid_history.update(history)
        signature = signature, "grid-history50-groups", sorted(history.items())
    return signature


def transfer(output, loops, key_line, value, kind, statement, save, history):
    helper = "UMSF50_GridHistory" if history else "UMSF50_GridCell"
    if save:
        for target,phase in ((output.checks,1),(output.stock_checks,2)):
            target.extend(f"    {i}=0; while ({i}<{size}) {{" for i,size in loops)
            target.extend([key_line, f"    if (!{helper}(k,{value},{kind},{phase})) {{ return false; }}"])
            target.extend(f"    {i}+=1; }}" for i,_ in reversed(loops))
        return f"if (!{helper}(k,{value},{kind},0)) {{ return; }} " + statement
    if history:
        return f"if (!{helper}(k,{value},{kind},3)) {{ return; }} " + statement
    return statement
