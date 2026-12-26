"""Match preserved null subscriptions to verified timer fields and callbacks."""
from collections import Counter


def verify_timer_filters(stream, ends, rows):
    claims = {}
    timers = set()
    routes = {}
    for line in rows:
        if line.startswith("TimerFilter49\t"):
            tag, kind, owner, callback, *targets = line.split("\t")
            if kind!="trigger" or owner in routes or not targets or sorted(set(targets))!=targets:
                raise ValueError("Invalid timer filter evidence "+owner)
            routes[owner] = callback, targets
        if not line.startswith("Supported\t"):
            continue
        _,kind,path,reason = line.split("\t",3)
        if kind=="timer" and reason.startswith(("Startup timer array.", "Single startup timer.")):
            timers.add(path)
        if kind=="trigger" and reason.endswith(" Timer filter with verified startup operands."):
            claims[path] = reason
    if claims.keys()!=routes.keys():
        raise ValueError("Missing timer filter binding")
    if not routes:
        return
    seen = Counter()
    for i,token in enumerate(stream[:-5]):
        if token.text!="TriggerAddEventTimer" or stream[i+1].text!="(":
            continue
        owner = stream[i+2].text
        if owner in routes:
            if ends[i+1]!=i+5 or stream[i+3].text!="," or stream[i+4].text!="null":
                raise ValueError("Changed timer registration "+owner)
            seen[owner]+=1
    for owner,(callback,targets) in routes.items():
        prefix = f"Single startup binding {callback}, TriggerAddEventTimer."
        if seen[owner]!=1 or not claims[owner].startswith(prefix) or not set(targets)<=timers:
            raise ValueError("Unverified timer filter "+owner)
