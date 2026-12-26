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
    operands = dict(_filter_operands(stream, ends, {callback for callback, _ in routes.values()}))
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
        if operands[callback] != set(targets) or seen[owner]!=1 or not claims[owner].startswith(prefix) or not set(targets)<=timers:
            raise ValueError("Unverified timer filter "+owner)


def _filter_operands(stream, ends, callbacks):
    """Follow a split callback into its emitted wait runner, without scanning unrelated handlers."""
    bodies = {}
    for i, token in enumerate(stream):
        if token.text != "{" or i < 3 or stream[i-1].text != ")":
            continue
        name = stream[ends[i-1]-1].text
        if name in callbacks or name.startswith("UMSW_Run"):
            if name in bodies:
                raise ValueError("Duplicate timer callback " + name)
            bodies[name] = range(i+1, ends[i])
    for callback in callbacks:
        pending, visited, found = [callback], set(), set()
        while pending:
            name = pending.pop()
            if name in visited:
                continue
            visited.add(name)
            if name not in bodies:
                raise ValueError("Missing timer callback " + name)
            for i in bodies[name]:
                symbol = stream[i].text
                if symbol.startswith("UMSW_Run") and stream[i+1].text == "(":
                    pending.append(symbol)
                if symbol != "EventTimer" or stream[i+1].text != "(":
                    continue
                if ends[i+1] != i+2:
                    raise ValueError("Unexpected timer argument " + name)
                if stream[i-1].text in ("==", "!="):
                    start = i-2
                    while True:
                        if stream[start].text == "]":
                            start = ends[start]-1
                        if stream[start-1].text != ".":
                            break
                        start -= 2
                    stop = i-1
                elif stream[i+3].text in ("==", "!="):
                    start = i+4
                    stop = start+1
                    while stream[stop].text in ("[", "."):
                        stop = ends[stop]+1 if stream[stop].text == "[" else stop+2
                else:
                    raise ValueError("Opaque timer operand " + name)
                path = []
                j = start
                while j < stop:
                    if stream[j].text == "[":
                        if ends[j] != j+2 or stream[j+1].kind != "name" and not stream[j+1].text.isdecimal():
                            raise ValueError("Unstable timer index " + name)
                        path.append("[i0]")
                        j += 3
                    else:
                        path.append(stream[j].text)
                        j += 1
                found.add("".join(path))
        yield callback, found
