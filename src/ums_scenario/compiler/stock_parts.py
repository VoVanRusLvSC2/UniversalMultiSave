"""Join permanent panel children with published startup XML bindings."""
from dataclasses import dataclass

from ..analysis.startup_scope import conflicts
from ..frontend.recovery_ast import index
from ..presentation import binding_key


@dataclass(frozen=True)
class StockPart:
    path: str
    panel: str
    kind: str
    slots: str
    offset: int
    width: int
    low: int
    high: int

    def guard(self, before):
        # Vacancies must not evaluate an out-of-range target or register an
        # empty handle. Use the same coordinates on both verification passes.
        key = f'"{binding_key(self.path, "Control")}"'
        owner = binding_key(self.panel, "Control")
        slot = binding_key(self.slots, "Control")
        index = f"i0+{self.offset}" if self.width else str(self.offset)
        if self.width:
            key += '+"_"+IntToString(i0)'
        prefix = (f'UMSF50_StockPart({key},{"0" if before else self.path},{self.kind},'
                  f'"{owner}",{"0" if before else self.panel},')
        target = self.slots.replace("[i0]", f"[{index}]")
        suffix = str(before).lower()
        check = (f'if (!{prefix}"{slot}_"+IntToString({index}),'
                 f'{"0" if before else target},{suffix})) {{ return false; }}')
        if not self.width:
            return "    " + check
        empty = f'if (!{prefix}"",0,{suffix})) {{ return false; }}'
        return (f'    i0=0; while (i0<{self.width}) {{ if (i0>={self.low} && i0<{self.high}) '
                f'{{ {check} }} else {{ {empty} }} i0+=1; }}')

    def describe(self):
        return "\t".join(map(str, ("StockPart50", "Control", self.path, self.panel, self.kind, self.slots,
                                     self.offset, self.width, self.low, self.high)))


def bind(source, rows, panels, slots, triggers, shared, imports, report, checks, readbacks):
    if not panels or not slots:
        return []
    widths = {path: int(dims[0][1]) if dims else 0 for path, kind, dims in rows if kind=="Control"
              and (not dims or len(dims)==1 and dims[0][0]=="i0" and str(dims[0][1]).isdecimal())}
    result = []
    for field, host, kind, base, offset, loop, writes, *chain in index(source)["widgets"].get("stockParts", ()):
        path = field + ("[i0]" if loop else "")
        roster = base + "[i0]"
        width = widths.get(path, -1)
        low, high = loop or (0, 1)
        panel = panels.get(host)
        if (not panel or len(panel)!=2 or roster not in slots or triggers.get(chain[1])!=chain[0]
                or conflicts(chain, shared, imports) or not writes or width < 0
                or kind not in {"c_triggerControlTypeImage", "c_triggerControlTypeLabel"}
                or loop and not 0 <= low < high <= width <= 512
                or any(n.split(".")[0] in shared for n in (field, host, base))):
            continue
        if not set(range(low+offset, high+offset)).issubset(dict(slots[roster].cells)):
            continue
        row = f"Partial\tControl\t{path}\tExisting control"
        handler = f"Supported\ttrigger\t{chain[1]}\tSingle startup binding {chain[0]}, TriggerAddEventMapInit."
        if report.count(row)!=1 or not any(r.startswith(handler) for r in report):
            continue
        item = StockPart(path, host, kind, roster, offset, width, low, high)
        report[report.index(row)] = (f"Supported\tControl\t{path}\tStartup panel child. Immutable publication, "
                                     "relative slot, seat state and journal checked. Localized text by presence.")
        report.append(item.describe())
        checks.append(item.guard(True))
        readbacks.append(item.guard(False))
        result.append(item.describe())
    return sorted(result)
