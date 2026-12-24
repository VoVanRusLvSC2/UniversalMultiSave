"""Determine frame storage from initialized declarations and control flow."""
import math
import re
from itertools import product

from ..analysis.liveness import empty_handle, live_after_wait
from ..source import clean, TYPES


def array_indices(shape):
    """Expand small fixed arrays in deterministic row-major order."""
    dims = [int(n) for n in re.findall(r"\d+", shape)]
    if not dims or len(dims) > 4 or min(dims) < 1 or math.prod(dims) > 64:
        raise ValueError("unsupported local array size")
    return [
        "".join(f"[{i}]" for i in indices)
        for indices in product(*(range(d) for d in dims))
    ]


def wait_locals(pre, actions, reset=None, models=(), timers=(), sounds=(), private_group=None, borrowed=(), scalars=None, audiences=None):
    """Capture only values that can cross a wait, including loop indices."""
    variables = []
    live = None
    constants = []
    repeated = []
    stack = []
    for line in clean(actions).splitlines():
        if line.strip().endswith("{"):
            stack.append([line])
        elif line.strip() == "}":
            part = "\n".join(stack.pop())
            if part.strip().startswith(("for ", "while ")) and re.search(
                r"\b(?:Wait|UnitWaitUntilIdle|UnitGroupWaitUntilIdle|TriggerExecute|UMS_FilmCampaign|UMSW_EndFilm|TriggerWaitForTrigger|SoundWait|BankWait|PortraitWaitForLoad|SoundLengthQueryWait|UMSW_Audio|TransmissionSendForPlayer(?:Select)?)\s*\(",
                part,
            ):
                repeated.append(part)
        for group in stack:
            group.append(line)
    active = clean(actions)
    waits = [
        m.start()
        for m in re.finditer(
            r"\b(?:Wait|UnitWaitUntilIdle|UnitGroupWaitUntilIdle|TriggerExecute|UMS_FilmCampaign|UMSW_EndFilm|TriggerWaitForTrigger|SoundWait|BankWait|PortraitWaitForLoad|SoundLengthQueryWait|UMSW_Audio|TransmissionSendForPlayer(?:Select)?)\s*\(",
            active,
        )
    ]
    for line in pre.splitlines():
        line = line.strip()
        if not line or line.startswith("//"):
            continue
        if line.startswith("const "):
            constants.append(line)
            continue
        match = re.fullmatch(r"(\w+)((?:\[\d+\])*)\s+(\w+);", line)
        if not match:
            raise ValueError("custom local declaration")
        kind, size, name = match.groups()
        constants.append(line)
        if scalars is not None and not size and kind in ("int", "fixed"):
            scalars.append((kind, name))
        if (name == private_group or name in borrowed) and not size:
            continue
        if audiences is not None and kind=="playergroup" and not size:
            audiences.append(name)
        test = r"\b" + name + r"\b"
        uses = [m.start() for m in re.finditer(test, active)]
        if not uses:
            continue
        if not any(uses[0] < pos < uses[-1] for pos in waits) and not any(
            re.search(test, b) for b in repeated
        ):
            continue
        if kind not in TYPES or size or kind=="unit":
            if live is None:
                live = live_after_wait(actions)
            if name not in live:
                continue
        if reset is not None and kind in ("actor", "transmissionsource") and waits:
            factory = empty_handle(actions, name, kind)
            if factory:
                reset.append(f"{name}={factory};")
                continue
        if kind=="actor" and size and any(k.startswith(name+"[") for k in models):
            variables.extend((kind,name+i) for i in array_indices(size) if name+i in models)
            continue
        if not size and ((kind=="sound" and name in sounds) or (kind=="actor" and name in models) or (kind=="timer" and name in timers)):
            variables.append((kind,name))
            continue
        if kind not in TYPES and kind not in {"playergroup", "trigger", "region", "bitmask", "doodad"}:
            raise ValueError("live " + kind + " local")
        if size:
            variables.extend((kind, name + index) for index in array_indices(size))
        else:
            variables.append((kind, name))
    return constants, variables


def shared_slots(fields, counts, actions, sleep_lines, count, required=None):
    """Reuse frame cells only when suspension-point live ranges are disjoint.

    All accesses are typed. Restoring a shared slot into a dead local is safe
    because every path to its next use assigns a fresh value first.
    """
    if count!=len(sleep_lines) or count*len(fields)<512:
        return fields, counts, {}
    if set(counts)-{"int","bool","fixed","text","string","unit","point","unitgroup",
                     "player","playergroup","byte","trigger"}:
        return fields, counts, {}
    by_line={}
    try:
        live_after_wait(actions,by_line)
    except ValueError:
        return fields, counts, {}
    if not set(sleep_lines.values()).issubset(by_line):
        return fields, counts, {}
    # A constructor may read a local only on the restored side of a yield.
    # Include that read before assigning overlapping frame storage.
    by_pc={pc:set(by_line[line]).union((required or {}).get(pc, ())) for pc,line in sleep_lines.items()}
    active={}
    output=[]
    sizes={}
    occupied={}
    for var,slot in fields:
        kind=re.fullmatch(r"uwData([a-z]+)\d+",slot)[1]
        name=var.partition("[")[0]
        # Arrays may have dynamic indices. Keep each element independent.
        points=set(by_pc) if "[" in var or name.startswith(("uwOverlay48","uwBound47End","uwPanel47","uwBorrowed47_","uwRect47")) else {pc for pc,names in by_pc.items() if name in names}
        if not points:
            continue
        pools=occupied.setdefault(kind,[])
        j=next((i for i,used in enumerate(pools) if points.isdisjoint(used)),len(pools))
        if j==len(pools):
            pools.append(set())
        pools[j].update(points)
        sizes[kind]=len(pools)
        assigned="uwData"+kind+str(j+1)
        output.append((var,assigned))
        for pc in points:
            active.setdefault(pc,[]).append((var,assigned))
    # Clear inactive slots on reuse, including handle-bearing values.
    defaults={"int":"0","byte":"0","bool":"false","fixed":"0.0","player":"0"}
    for pc in by_pc:
        assignments=active.setdefault(pc,[])
        done={a for _,a in assignments}
        for kind,n in sizes.items():
            for j in range(1,n+1):
                slot="uwData"+kind+str(j)
                if slot not in done:
                    assignments.append((defaults.get(kind,"null"),slot))
    return output,sizes,active


class FrameStores:
    """Emit shared typed writes outside large, deeply nested Galaxy branches."""

    def __init__(self,owner,counts,steps):
        self.helpers=[]
        self.batches=[]
        if steps<24 or steps*sum(counts.values())<400:
            return
        slots=[]
        for kind,n in counts.items():
            typ={"localrect":"region","localcircle":"region","until":"fixed","popup":"int","waitsound":"sound","visualunit":"unit","control":"int","player":"int","image":"int"}.get(kind,kind)
            slots.extend((f"uwData{kind}{j}",typ) for j in range(1,n+1))
        for i in range(0,len(slots),12):
            batch=slots[i:i+12]
            name=f"UMSW_Store{owner}_{i//12}"
            params=", ".join(f"{typ} a{j}" for j,(_,typ) in enumerate(batch))
            self.helpers.append(f"void {name}(int i, {params}) {{")
            self.helpers.extend(f"    {slot}[i]=a{j};" for j,(slot,_) in enumerate(batch))
            self.helpers.append("}")
            self.batches.append((name,[slot for slot,_ in batch]))

    def writes(self,values):
        if not self.batches:
            for slot,value in values.items():
                yield f"{slot}[uwSlot]={value};"
            return
        for name,batch in self.batches:
            args=",".join(values[slot] for slot in batch)
            yield f"{name}(uwSlot,{args});"
