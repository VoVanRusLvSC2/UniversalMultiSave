"""Join anonymous slot producers to the final startup and UI registries."""
from collections import Counter
import re

from ..presentation import binding_key
from ..templates import galaxy


def certify(producers, rows, persistent, fixed, includes, report, checks, lines):
    if not producers or includes.intersection({
        "DialogDestroy", "DialogControlDestroy", "DialogDestroyAll", "DialogControlDestroyAll",
        "DialogControlGetDialog", "EventDialogControl", "DialogControlLastCreated", "DialogLastCreated",
    }):
        return ()
    counts = Counter(entry[0] for entry in persistent.values())
    size = {path: int(dims[0][1]) for path, kind, dims in rows
            if kind=="Control" and len(dims)==1 and str(dims[0][1]).isdigit()}
    certified = []
    calls = []
    menus = False
    for field, (callback, trigger, slots, *parents) in sorted(producers.items()):
        path = field + "[i0]"
        if (not slots or len(slots)>32 or path not in size or size[path]>64
                or set(includes).intersection((field, callback, trigger))
                or trigger not in persistent or counts[callback]!=1 or fixed.get(trigger)!=callback
                or persistent[trigger][1]!=["TriggerAddEventMapInit"]
                or not re.fullmatch(r"[a-zA-Z_]\w*",field)):
            continue
        label = f"Partial\tControl\t{path}\tExisting control"
        if report.count(label)!=1 or any(int(i)>=size[path] for i in slots):
            continue
        key = binding_key(path, "Control")
        sibling=parents[0] if parents else f"{field}[{next(iter(slots))}]"
        # Bind every populated slot and reject stale IDs in unused cells.
        # All slots in the same family must be distinct, even for equal kinds.
        known=[]
        for i in range(size[path]):
            var = f"{field}[{i}]"
            seen = " || ".join(f"{var}=={other}" for other in known)
            if str(i) not in slots:
                seen = f"{var}!=c_invalidDialogControlId"
            if seen:
                calls.append(f'    if ({seen}) {{ DataTableSetString(true,"UMS.Block","Invalid startup slot {var}"); return false; }}')
            if str(i) in slots:
                calls.append(f'    if (!UMSF47_StartupSlot("{key}_{i}",{var},{sibling},{slots[str(i)]},save)) {{ return false; }}')
                if parents and slots[str(i)] in ("c_triggerControlTypePulldown","c_triggerControlTypeListBox"):
                    menus=True
                    calls.append(f'    if (!UMSF48_Choice("{key}_{i}",{var},save)) {{ return false; }}')
                    report.append(f"ChoiceRows\t{path}\t{i}\t{key}_{i}\t{sibling}")
                known.append(var)
        report[report.index(label)]=(f"Supported\tControl\t{path}\tSingle startup dialog, {len(slots)} immutable slots. "
                                     "Type, common parent and seat flags checked.")
        report.append(f"StartupSlots\t{path}\t{callback}\t{len(slots)}")
        shape=(path, callback, tuple(slots.items()))
        certified.append((*shape, sibling) if parents else shape)
    if certified:
        if menus:
            lines.append(galaxy("StartupChoice"))
        lines.append(galaxy("StartupSlots").replace("@checks", "\n".join(calls)))
        checks.append("        if (!UMSF47_StartupSlots(false)) { return false; }")
    return tuple(certified)
