"""Private, dynamically registered circle events. No map-specific selectors."""
from collections import Counter, defaultdict
import json

from ..frontend.recovery_ast import call_sites, permanent_triggers
from ..parser.lexer import tokens, pairs
from ..templates import galaxy


def _spell(source):
    return "".join(t.text for t in tokens(source))


def _emit(name, **values):
    text = galaxy(name)
    for k, v in values.items():
        text = text.replace("@"+k, str(v))
    return text


def _private_owner(scripts, libraries, key, callback):
    from ..frontend.recovery_ast import _query, _parser_input

    if not {key, callback} <= scripts.private_include_names:
        return False
    owners = [src for src in libraries if key in src and callback in src]
    return len(owners)==1 and _query("umsCircleOwner", _parser_input(owners[0]), key, callback)


def instrument(source, runtime, scripts, clocks, libraries=()):
    """Only take ownership if *all* uses reach the emitted workers unchanged."""
    event = "TriggerAddEventUnitRegion"
    if event not in runtime or "RegionCircle" not in runtime or "UMSC47_" in source or "umsc47" in source:
        return runtime
    if "DataTableClear" in source or "UMS.Circles." in source:
        return runtime
    plans = permanent_triggers(source, clocks, dynamic_circles=True)
    if not plans:
        return runtime
    sites = call_sites(runtime, {event, "UMSX_"+event})
    if not sites:
        return runtime
    stream = list(tokens(runtime))
    ends = pairs(stream)
    offsets = {t.start:i for i,t in enumerate(stream)}
    observed = defaultdict(list)
    for start, stop, name in sites:
        i = offsets[start]
        args = stream[i+2:ends[i+1]]
        if not args or args[0].text not in plans:
            continue
        key = args[0].text
        if (len(args)<10 or args[4].text not in ("RegionCircle","UMSR47_RegionCircle")
            or [a.text for a in args[1:4]] != [",","null",","]):
            plans.pop(key)
            continue
        observed[key].append((args[4], "".join(a.text for a in args[5:])))
    libraries = tuple(libraries)
    patches, definitions = [], []
    for key, (callback, rows) in sorted(plans.items()):
        if key in {"phase","total","row","slot","i","n","same","fresh","shape"}:
            continue
        if key in scripts.worker_triggers or key in scripts.static_refs:
            continue
        if key in scripts.include_names and not _private_owner(scripts, libraries, key, callback):
            continue
        if "uwMap" in runtime and any(
            t.text==key and i>=2 and stream[i-1].text=="=" and stream[i-2].text=="]"
            for i,t in enumerate(stream)
        ):
            continue
        wanted = Counter("("+_spell(p)+","+r+"),"+e for p,r,e in rows)
        actual = observed[key]
        if Counter(s for _,s in actual)!=wanted or len({t.text for t,_ in actual})!=1:
            continue
        idx = len(definitions)+1
        radius, enter = rows[0][1:]
        constructor = actual[0][0].text
        definitions.append(_emit("CircleRecord", id=idx, radius=radius, constructor=constructor))
        scripts.circle_events[key] = (idx, callback, constructor, rows)
        patches.extend((t.start,t.end,"UMSC47_Circle"+str(idx)) for t,_ in actual)
    if not definitions:
        return runtime
    # A vision wrapper must be declared before this wrapper calls it.
    insert = 0
    if any(v[2]=="UMSR47_RegionCircle" for v in scripts.circle_events.values()):
        bodies = [ends[ends[i+1]+1] for i,t in enumerate(stream)
                  if t.text=="UMSR47_RegionCircle" and i and stream[i-1].text=="region"
                  and stream[i+1].text=="(" and stream[ends[i+1]+1].text=="{"]
        # On script-only maps the verified wrapper lives in the original
        # include, which precedes every generated worker in the game copy.
        header = galaxy("VisionOwners").split("int UMSR47_Recipe(",1)[0].strip()
        external = sum(header in lib for lib in libraries)
        if len(bodies)+external!=1 or (bodies and stream[bodies[0]].end>min(p[0] for p in patches)):
            scripts.circle_events.clear()
            return runtime
        if bodies:
            insert = stream[bodies[0]].end
    for start, end, value in sorted(patches, reverse=True):
        runtime = runtime[:start]+value+runtime[end:]
    return runtime[:insert]+"\n"+galaxy("CircleCodec")+"\n"+"\n".join(definitions)+"\n"+runtime[insert:]


def register(plans, rows, report, checks, lines):
    for key, (idx, callback, constructor, sites) in plans.items():
        if not any(path==key and kind=="trigger" and not dims for path,kind,dims in rows):
            raise ValueError(f"Missing dynamic trigger owner {key}")
        radius, enter = sites[0][1:]
        lines.append(_emit("CircleReplay",id=idx,target=key,callback=callback,radius=radius,enter=enter))
        checks.append(f'        if (!UMSC47_IO{idx}(1)) {{ DataTableSetString(true,"UMS.Block","Invalid circle subscriptions {key}"); return false; }}')
        data=json.dumps([idx,callback,constructor,sites],ensure_ascii=True,separators=(",",":"))
        report.append(f"CircleEvents\t{key}\t{data}")


def emit(plans, action):
    phase={"Save":0,"Prepare":2,"Restore":3}.get(action)
    if phase is None:
        return []
    error="UMS.Block" if phase==0 else "UMS.VerifyError"
    return [f'    if (!UMSC47_IO{idx}({phase})) {{ DataTableSetString(true,"{error}","Circle subscriptions {key}"); return; }}'
            for key, (idx, *_) in plans.items()]
