"""Pause and resume fades on UI that bypasses ordinary registration."""
from textwrap import indent

from ..source import shape
from ..templates import galaxy


def emit(lines, callbacks, report, rows, observed, isolated, external):
    width = 0
    fields = []
    for path, kind, loops in rows:
        if kind != "Control":
            continue
        if path in observed:
            live = "UMSL47_ImageLive(id)"
        elif path in isolated:
            parent = isolated[path]
            live = (f'{parent}>0 && !DataTableValueExists(true,"UMS.ui.retired."+IntToString({parent}))')
        elif external.get(shape(path)) == kind:
            live = '!DataTableValueExists(true,"UMS47.ExternalUIRetired")'
        else:
            continue
        stmt = galaxy("WidgetFadeSlot").replace("@field", path).replace("@live", live).rstrip()
        for index, size in reversed(loops):
            stmt = (f"{index}=0; while ({index}<{size}) {{\n" + indent(stmt,"    ")
                    + f"\n    {index}+=1;\n}}")
        width = max(width,len(loops))
        fields.append(indent(stmt,"    "))
        report.append(f"WidgetFadeHold\tControl\t{path}\tRebind after preparation")
    if fields:
        locals_ = "\n".join(f"    int i{i};" for i in range(width))
        lines.append(galaxy("WidgetFadeHold").replace("@locals",locals_).replace("@fields","\n".join(fields)))
        callbacks.bind(21,"UMSF48_PauseFades")
        callbacks.bind(22,"UMSF48_ResumeFades")
