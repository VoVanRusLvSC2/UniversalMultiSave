"""Generation-aware transfer of retained controls, parent dialogs and UI grids."""
from ..native import core
from ..templates import galaxy


def emit_samples(graph, lines, signature):
    if graph.samples or graph.registered_samples:
        lines.append(galaxy("StockSample49"))
    if graph.registered_samples:
        signature = (signature, "registered-samples50", sorted(graph.registered_samples.items()))
    if graph.samples:
        signature = (signature, "stock-samples49", sorted(graph.samples.items()))
    return signature


variant_guard = core.variant_guard


def bind_windows(graph, scripts, rows, scalar, rebuild, observed, lines, signature):
    from ..source import shape

    for path, kind, _ in rows:
        if kind != "Dialog" or path not in observed or path not in scalar and path not in rebuild:
            continue
        effects = scripts.registered_windows.get(shape(path))
        if effects and not (scalar.get(path) or rebuild[path])[0]:
            graph.registered_windows[path] = effects
    for parent, (children, effects) in scripts.relative_hosts.items():
        if (parent in scalar and parent in observed and not scalar[parent][0]
                and all(child in scalar and child in graph.registered_windows for child in children)):
            graph.registered_windows[parent] = effects
            graph.relative_hosts.update(dict.fromkeys(children, parent))
    if graph.relative_hosts:
        lines.append(galaxy("RelativeHost50"))
        signature = (signature, "relative-host50", sorted(graph.relative_hosts.items()))
    if graph.registered_windows:
        signature = (signature, "window-empty49", sorted(graph.registered_windows))
        lines.append(galaxy("RegisteredWindow49"))
    return signature
