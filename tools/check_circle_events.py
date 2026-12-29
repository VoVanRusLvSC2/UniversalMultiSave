"""Audit runtime region subscriptions in the emitted archive."""
import json
from collections import Counter

from ums_scenario.verification.packed_tokens import matching_names
from ums_scenario.parser.lexer import tokens
from ums_scenario.templates import galaxy


def _expected(name, **values):
    # Reconstruct the expected text independently of the Rust compiler.
    text = galaxy(name)
    for key, value in values.items():
        text = text.replace("@" + key, str(value))
    return text


def verify_circles(stream, ends, rows, wrappers=()):
    plans = {}
    for line in rows:
        if line.startswith("CircleEvents\t"):
            _, key, raw = line.split("\t")
            if key in plans:
                raise ValueError(f"Duplicate circle owner {key}")
            plans[key] = json.loads(raw)
    if not plans:
        if matching_names(stream, "UMSC47_Circle"):
            raise ValueError("Missing circle event report")
        return 0
    values = [t.text for t in stream]
    positions = {}
    for i, t in enumerate(values):
        if i+1<len(values) and values[i+1]=="(":
            positions.setdefault(t,[]).append(i)

    def verify_body(name, expected, owner=None):
        for t in tokens(expected):
            if t.text.startswith("UMSC47_") and t.text not in positions:
                raise ValueError(f"Missing circle helper {t.text}")
        from ums_scenario.presentation import observed_calls
        body = [t.text for t in tokens(expected)]
        if name.startswith("UMSC47_IO") and any(values[i]=="UMSX_TriggerDestroy" and values[i+2] in ("fresh",owner)
                                                 for i in positions.get("UMSX_TriggerDestroy",[])):
            body = [t.text for t in tokens(observed_calls(expected))]
        at = body.index(name)
        matches = [i for i in positions.get(name,[]) if values[i-at:i-at+len(body)]==body]
        if len(matches)!=1:
            raise ValueError(f"Changed circle event implementation {name}")

    verify_body("UMSC47_Number",galaxy("CircleCodec"))
    hosts = {"UMS_AutoSave":0, "UMS_AutoCheckFields":1, "UMS_AutoPrepareFields":2, "UMS_AutoRestore":3}
    scopes = {}
    for fn, phase in hosts.items():
        bodies = [ends[p+1]+1 for p in positions.get(fn,[]) if values[ends[p+1]+1]=="{"]
        if len(bodies)!=1:
            raise ValueError(f"Missing circle lifecycle {fn}")
        scopes[phase] = (bodies[0],ends[bodies[0]])
    all_sites=0
    for target, (idx, callback, constructor, sites) in plans.items():
        if constructor!="RegionCircle" and constructor not in wrappers:
            raise ValueError(f"Unverified circle constructor for {target}")
        name="UMSC47_Circle"+str(idx)
        io="UMSC47_IO"+str(idx)
        if (not sites or any(len(site) != 3 or site[1:] != sites[0][1:] for site in sites)
                or sites[0][2] not in ("true", "false")):
            raise ValueError(f"Inconsistent circle subscriptions for {target}")
        radius, enter=sites[0][1:]
        verify_body(name,_expected("CircleRecord", id=idx, radius=radius, constructor=constructor))
        verify_body(io,_expected("CircleReplay",id=idx,target=target,callback=callback,radius=radius,enter=enter), target)
        expected=Counter(tuple(t.text for t in tokens(f"{target},null,{name}({p},{r}),{e}"))
                         for p,r,e in sites)
        actual=Counter()
        for event in ("UMSX_TriggerAddEventUnitRegion","TriggerAddEventUnitRegion"):
            for p in positions.get(event,[]):
                if values[p+2]==target:
                    actual[tuple(values[p+2:ends[p+1]])]+=1
        if actual!=expected or len(positions[name])!=len(sites)+1:
            raise ValueError(f"Changed circle subscriptions for {target}")
        for phase,(first,last) in scopes.items():
            found = [i for i in positions[io] if first<i<last]
            if len(found)!=1 or values[found[0]-1:found[0]+4]!=["!",io,"(",str(phase),")"]:
                raise ValueError(f"Missing circle phase {phase} for {target}")
        all_sites+=len(sites)
    return all_sites
