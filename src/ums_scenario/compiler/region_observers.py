"""Mirror closed region batches at their actual foreground and replay sites."""
from collections import defaultdict
from bisect import bisect_left
from dataclasses import dataclass

from ..frontend.recovery_ast import call_sites, permanent_triggers
from ..presentation import binding_key
from ..parser.lexer import tokens
from ..templates import galaxy

EVENT = "TriggerAddEventUnitRegion"
PREFIX = "UMS.listen50."


def exclusive_owner(text, extra, start, end, handler, others):
    """Prove the remaining trigger references admit replacement of its handle."""
    start -= bisect_left(extra,start)
    end -= bisect_left(extra,end)
    rest = "\n".join([text[:start]+";"+text[end:],*others])
    target = permanent_triggers(rest,replacement_owners=True).get(handler)
    if target and target[1:]==[[]]:
        return target[0]


def phase_calls(plans, action, helper, kind):
    phase={"Save":0,"Check":1,"Prepare":2,"Restore":3}.get(action)
    if phase is None:
        return []
    error="UMS.Block" if phase<2 else "UMS.VerifyError"
    failure="return false;" if phase==1 else "return;"
    lines=[]
    for field in sorted(plans):
        key=binding_key(field,kind)
        lines.append(f'    if (!{helper}{key}({phase})) {{ DataTableSetString(true,"{error}","Region listener {field}"); {failure} }}')
    return lines


def record(area, handler):
    return (galaxy("UnionRecord50").strip().replace("@key",binding_key(area,"region"))
            .replace("@area",area).replace("@handler",handler))


def bindings(ops):
    return [(handler, area, entering) for op, area, *args in ops if op == "bind"
            for handler, entering in [args]]


def receipt(handler, callback, area, direction, many):
    return (galaxy("RegionReceipt50").strip().replace("@callback", callback)
            .replace("@handler", handler).replace("@area", area)
            .replace("@enter", direction).replace("@many", many))


def journal(number, entries, callbacks=None):
    """Use the same ordinal, target and direction in both execution paths."""
    count = PREFIX + str(number)
    records, checks, release = [], [], []
    for ordinal, (handler, area, entering) in enumerate(entries, 1):
        previous = (f'!DataTableValueExists(true,"{count}")' if ordinal == 1 else
                    f'DataTableValueExists(true,"{count}") && DataTableGetInt(true,"{count}")=={ordinal-1}')
        def render(name):
            return (galaxy(name).strip().replace("@slot", f"{count}.{ordinal}")
                    .replace("@previous", previous).replace("@count", count)
                    .replace("@ordinal", str(ordinal)).replace("@handler", handler)
                    .replace("@area", area).replace("@enter", entering))
        records.append(render("RegionObserve50"))
        checks.append(render("RegionListen50"))
        release.append(render("RegionRelease50"))
    if callbacks:
        for handler, callback in callbacks.items():
            targets = [(a,e) for h,a,e in entries if h==handler]
            checks.append(receipt(handler, callback, *targets[0], str(len(targets)>1).lower()))
    release.append(f'DataTableValueRemove(true,"{count}");')
    verify = (galaxy("RegionCount50").strip().replace("@count", count)
              .replace("@size", str(len(entries))).replace("@bindings", "\n".join(checks)))
    return records, verify, "\n".join(release)


@dataclass(frozen=True)
class Site:
    component: object
    end: int
    args: str
    preceding: str


def _sites(units, targets):
    """Match calls by AST offset once per component, before any instrumentation."""
    found = defaultdict(list)
    for path, text in units.items():
        if EVENT not in text or not any(name in text for name in targets):
            continue
        sites = call_sites(text, {EVENT, "UMSX_"+EVENT})
        if sites is None:
            return None
        starts = {pos for pos, _, _ in sites}
        if not starts:
            continue
        stream = list(tokens(text))
        for i, t in enumerate(stream):
            if t.start not in starts or i+2 >= len(stream):
                continue
            handler = stream[i+2].text
            if handler not in targets:
                continue
            if not i or stream[i-1].text not in (";", "{", "}"):
                return None
            # The sealed AST accepts only scalar, member and literal slot
            # accesses. Compare all tokens rather than re-evaluating an index.
            end = i+1
            while end < len(stream) and stream[end].text != ";":
                end += 1
            if end == len(stream):
                return None
            args = "".join(v.text for v in stream[i+1:end+1])
            begin = i-1
            while begin and stream[begin-1].text not in (";", "{", "}"):
                begin -= 1
            preceding = "".join(v.text for v in stream[begin:i])
            found[targets[handler]].append(Site(path, stream[end].end, args, preceding))
    return found


def observe(runtime, libraries, scripts):
    """A transformed worker may now own the batch instead of its original file.

    Require each sequence in exactly one component. Plan all changes against
    the same AST and splice the final text only once per component.
    """
    plans = scripts.region_batches
    candidates = scripts.union_candidates
    if not plans and not candidates:
        return runtime
    units = {None: runtime, **libraries}
    if any("DataTableClear" in text or PREFIX in text or "UMS.union50." in text for text in units.values()):
        return runtime
    targets = {handler: number for number, (_, _, callbacks) in enumerate(plans, 1)
               for handler in callbacks}
    for area,(handler,*_) in candidates.items():
        if handler in targets or handler in scripts.circle_events:
            return runtime
        targets[handler] = area
    found = _sites(units, targets)
    if found is None:
        return runtime

    edits = defaultdict(list)
    for number, (_, ops, _) in enumerate(plans, 1):
        entries = bindings(ops)
        sites = found[number]
        if len({s.component for s in sites}) != 1:
            continue
        if [s.args for s in sites] != [f"({h},null,{a},{e});" for h,a,e in entries]:
            continue
        records, _, _ = journal(number, entries)
        for site, body in zip(sites, records, strict=True):
            edits[site.component].append((site.end, body))
        scripts.observed_batches.add(number)
    for area, plan in candidates.items():
        handler, _, direction, _, part = plan
        if len(found[area])!=1:
            continue
        site = found[area][0]
        # The vision observer can wrap either shape constructor.
        prefix = site.preceding.replace("UMSR47_RegionRect(","RegionRect(").replace("UMSR47_RegionCircle(","RegionCircle(")
        if site.args!=f"({handler},null,{area},{direction});" or prefix!=f"RegionAddRegion({area},{part});":
            continue
        edits[site.component].append((site.end, record(area,handler)))
        scripts.union_events[area]=plan
    for path, changes in edits.items():
        text, cursor, pieces = units[path], 0, []
        for end, body in sorted(changes):
            pieces.extend((text[cursor:end], "\n", body, "\n"))
            cursor = end
        pieces.append(text[cursor:])
        units[path] = "".join(pieces)
    runtime = units.pop(None)
    libraries.update(units)
    return runtime
