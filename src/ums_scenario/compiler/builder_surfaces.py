"""Reuse the dialog registry for scalar UI builders with incomplete lifetimes."""
from ..presentation import binding_key
from ..templates import galaxy


def bind(graph, rows, builders, report, lines, checks):
    pending = {line.split("\t")[2] for line in report
               if line.startswith("Partial\tDialog\t") and line.endswith("\tUI-only builder and live controls")}
    claimed = graph.windows.keys() | graph.fixed_windows.keys() | graph.private_windows.keys()
    for path,kind,dims in rows:
        if kind!="Dialog" or dims or path not in builders or path not in pending or path in claimed:
            continue
        key = binding_key(path,kind)
        graph.builder_surfaces.add(path)
        checks.append(f'    if (!UMSF50_BuilderSurface("{key}",0,true)) {{ return false; }}')
        report.append(f"BuilderSurface50\tDialog\t{path}\t{key}")
    if graph.builder_surfaces:
        if not any("bool UMSF49_WindowRecord(" in line for line in lines):
            lines.append(galaxy("WindowGraph49"))
        lines.append(galaxy("BuilderSurface50"))
