"""Pause and resume fades on UI that bypasses ordinary registration."""
from textwrap import indent

from ..presentation import binding_key
from ..source import shape
from ..templates import galaxy


def emit(lines, callbacks, report, rows, observed, isolated, external, slots, factories, gaps, grids):
    width = 0
    fields = []
    for path, kind, loops in rows:
        if kind != "Control" or path in gaps:
            continue
        if path in slots or path in factories:
            # Use the same slot key as capture and preparation. A live ID
            # alone can refer to an unrelated widget after a panel rebuild.
            key = f'"{binding_key(path, kind)}"'
            key += "".join(f'+"_"+IntToString({index})' for index, _ in loops)
            live = slots[path].owns(key,"id") if path in slots else f"UMSL47_Owns({key},true,id)"
        elif path in observed:
            # Literal slots have their own guarded pass. Never let a slot
            # rejected there fall through to the less strict gap loop.
            live = "UMSL47_ImageLive(id)"
        elif path in isolated:
            parent = isolated[path]
            live = (f'{parent}>0 && !DataTableValueExists(true,"UMS.ui.retired."+IntToString({parent}))')
        elif external.get(shape(path)) == kind:
            live = '!DataTableValueExists(true,"UMS47.ExternalUIRetired")'
        elif path in grids:
            # A local grid has no ordinary registry entry. ForgetControl
            # removes fadeEnd on retirement, even if a map keeps the ID.
            live = ""
        else:
            continue
        guard = f" && {live}" if live else ""
        stmt = galaxy("WidgetFadeSlot").replace("@field", path).replace("@guard", guard).rstrip()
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
