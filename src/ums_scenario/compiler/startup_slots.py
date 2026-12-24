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
    for field, (callback, trigger, slots) in sorted(producers.items()):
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
        first = next(iter(slots))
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
                calls.append(f'    if (!UMSF47_StartupSlot("{key}_{i}",{var},{field}[{first}],{slots[str(i)]},save)) {{ return false; }}')
                known.append(var)
        report[report.index(label)]=(f"Supported\tControl\t{path}\tSingle startup dialog, {len(slots)} immutable slots. "
                                     "Type, common parent and seat flags checked.")
        report.append(f"StartupSlots\t{path}\t{callback}\t{len(slots)}")
        certified.append((path, callback, tuple(slots.items())))
    if certified:
        lines.append(galaxy("StartupSlots").replace("@checks", "\n".join(calls)))
        checks.append("        if (!UMSF47_StartupSlots(false)) { return false; }")
    return tuple(certified)
