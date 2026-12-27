"""Join a finite marker's original recipe to its sole executable publication."""
from hashlib import sha256
from ..frontend.recovery_ast import call_sites
from ..parser.lexer import tokens
from ..templates import galaxy


def key(field):
    return "Marker"+sha256(field.encode()).hexdigest()[:16]


def render(name, field, spec):
    number, span = spec[:2]
    return (galaxy(name).replace("@field", field).replace("@id", str(number))
            .replace("@model",spec[2] if len(spec)==3 else "").replace("@span",span).replace("@key",key(field)))


def _sites(source, fields):
    if "PingLastCreated" not in source:
        return []
    calls = call_sites(source, {"PingLastCreated"}, exclude_local=True)
    if not calls:
        return []
    stream = list(tokens(source))
    at = {t.start:i for i,t in enumerate(stream)}
    result = []
    for start,end,_ in calls:
        i = at[start]
        if (i>=2 and stream[i-1].text=="=" and stream[i-2].text in fields
                and [t.text for t in stream[i+1:i+3]]==["(",")"]):
            result.append((stream[i-2].text,start,stream[i+2].end))
    return result


def observe(original, source, workers, libraries, markers, catalog):
    from ..rewind import persistent_arrays
    if not markers or "libNtve_gf_CreatePingFacingAngle" not in original:
        return source, workers
    spans, models = {}, {}
    persistent_arrays(original,scalar=True,strict="readback",spans=spans,models=models)
    fields = spans.keys() & set(markers)
    units = [source,workers,*libraries.values()]
    if not fields or any("UMSP50_" in unit or "umsp50" in unit for unit in units):
        return source,workers
    sites = {}
    for part in (0,1):
        for field,start,end in _sites(units[part],fields):
            sites.setdefault(field,[]).append((part,start,end))
    edits = []
    helpers = []
    for field in sorted(sites):
        if len(sites[field])!=1 or any(field in lib for lib in libraries.values()):
            continue
        part,start,end = sites[field][0]
        number = len(catalog)+1
        catalog[field] = number,spans[field]
        helpers.append(render("MarkerClock50",field,catalog[field]))
        stamp = key(field)
        if f"UMSM50_Resolve{stamp}(" in workers:
            # The worker already stores an ordinal. Its binding must never
            # silently fall back to the latest assignment of the map field.
            catalog[field] += (models[field],)
            helpers.append(render("MarkerSeries50",field,catalog[field]))
            value = f"UMSM50_Publish{stamp}({field},PingLastCreated(),{spans[field]})"
        else:
            value = f"UMSP50_Arm{number}(PingLastCreated(),{spans[field]})"
        edits.append((part,start,end,value))
    for part,start,end,value in sorted(edits,reverse=True):
        units[part]=units[part][:start]+value+units[part][end:]
    for field in fields:
        if f"UMSM50_Resolve{key(field)}(" in workers and len(catalog.get(field, ()))!=3:
            raise ValueError(f"Unmatched marker frame for {field}")
    return units[0],"".join(helpers)+units[1]
