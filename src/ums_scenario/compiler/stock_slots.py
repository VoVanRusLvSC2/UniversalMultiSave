"""Join a static XML hookup roster to the stock geometry and seat codecs."""
from dataclasses import dataclass
import re

from ..analysis.startup_scope import conflicts
from ..presentation import binding_key
from ..templates import galaxy


@dataclass(frozen=True)
class StockSlots:
    width: int
    kind: str
    sized: bool
    cells: tuple[tuple[int, str], ...]

    def symbol(self, field):
        return "UMSF50_Layout"+binding_key(field, "Control")

    def render(self, field):
        method = "UMSF50_SizedControl" if self.sized else "UMSF49_StockState"
        branches = [f"    if (slot=={i}) {{ return {method}(key,id,{path},phase,{self.kind}); }}"
                    for i,path in self.cells]
        return galaxy("LayoutSlots50").replace("@symbol",self.symbol(field)).replace(
            "    // @branches", "\n".join(branches))

    def guard(self, field, phase):
        # Both validators use the same key expression and loop extent.
        target = field if phase==2 else "0"
        key = binding_key(field,"Control")
        return (f'    i0=0; while (i0<{self.width}) {{ '
                f'if (!{self.symbol(field)}("{key}_"+IntToString(i0),{target},i0,{phase})) '
                '{ return false; } i0+=1; }')


def bind(source, rows, routes, triggers, includes, report, positioned, excluded, imports=()):
    from ..frontend.recovery_ast import index

    if not routes or "DialogControlHookupStandard" not in source:
        return {}
    tree = index(source)
    if tree.get("errors"):
        return {}
    limits = {path:int(dims[0][1]) for path,kind,dims in rows
              if kind=="Control" and len(dims)==1 and dims[0][0]=="i0" and str(dims[0][1]).isdecimal()}
    plans = {}
    bindings = dict(routes)
    for name,width,sized,count,callback,handle,*chain in tree.get("widgets",{}).get("stockSlots",()):
        path = name+"[i0]"
        if (path in excluded or width!=limits.get(path) or conflicts(chain,includes,imports)
                or triggers.get(handle)!=callback or includes.intersection(
                    (name.split(".")[0],handle,callback,"DialogControlHookupStandard",
                     "DialogControlLastCreated","DialogControlDestroyAll","DialogDestroyAll"))):
            continue
        required=f"Supported\ttrigger\t{handle}\tSingle startup binding {callback}, TriggerAddEventMapInit."
        if sum(r.startswith(required) for r in report)!=1:
            continue
        rules=bindings.get(path, ())
        if len(rules)<2 or name not in tree["positionedLayouts"]:
            continue
        kind=rules[0][1]
        if kind not in {"c_triggerControlTypePanel","c_triggerControlTypeButton"}:
            continue
        if not all(len(axes)==1 and axes[0].isdecimal() and int(axes[0])<width and k==kind
                   and re.fullmatch(r'"[a-zA-Z0-9_/$.:@ -]+"',layout) for axes,k,layout in rules):
            continue
        cells=tuple(sorted((int(axis[0]),layout) for axis,_,layout in rules))
        if (len(set(i for i,_ in cells))!=len(cells)
                or len({layout.lower() for _,layout in cells})!=len(cells)):
            continue
        marker=f"Partial\tControl\t{path}\tStock layout with {len(rules)} binding rules."
        matches=[i for i,r in enumerate(report) if r.startswith(marker)]
        if len(matches)!=1:
            continue
        plan=StockSlots(width,kind,sized,cells)
        plans[path]=plan
        positioned.add(path)
        report[matches[0]]=(f"Supported\tControl\t{path}\tStartup layout array. {len(cells)} bindings, "
                            f"{width-len(cells)} vacant slots. XML paths, types and authored geometry checked. "
                            "Engine template internals excluded.")
        report.append(f"LayoutSlots50\tControl\t{path}\t{width}\t{kind}\t{int(sized)}\t{callback}\t{handle}")
    return plans
