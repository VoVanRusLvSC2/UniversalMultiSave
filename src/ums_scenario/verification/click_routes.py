"""Audit wildcard listeners and literal click comparisons across recreation."""
from collections import Counter
import re

from ..frontend.recovery_ast import index
from ..parser.lexer import tokens


def describe(source, triggers, controls, report):
    listeners, tests = index(source).get("widgets", {}).get("clicks", ((), ()))
    owners = {triggers[t]: t for t, count in Counter(listeners).items() if count == 1 and t in triggers}
    for (fn, field, slot), count in sorted(Counter(map(tuple, tests)).items()):
        path = field + ("[i0]" if slot else "")
        if fn not in owners or path not in controls:
            continue
        target = field + ("["+slot+"]" if slot else "")
        report.append(f"ClickRoute48\tControl\t{path}\t{owners[fn]}\t{fn}\t{target}\t{count}")


def verify_click_routes(stream, ends, rows):
    """Match the callback and exact field in the packed script, including the index."""
    expected = [r.split("\t") for r in rows if r.startswith("ClickRoute48\t")]
    if not expected:
        return 0
    controls = {r.split("\t")[2] for r in rows if r.startswith("LiveControl48\tControl\t")}
    words = [token.text for token in stream]
    callbacks = {r[4] for r in expected}
    bodies = {}
    subscriptions = Counter()
    creators = Counter()
    for i, word in enumerate(words[:-1]):
        if words[i+1] != "(":
            continue
        if word in callbacks and i and words[i-1] == "bool":
            start = ends[i+1]+1
            if words[start] == "{":
                if word in bodies:
                    raise ValueError(f"Duplicate click callback {word}")
                bodies[word] = words[start+1:ends[start]]
        if word in ("UMSX_TriggerAddEventDialogControl", "TriggerAddEventDialogControl"):
            subscriptions[tuple(words[i+2:ends[i+1]])] += 1
        if word == "TriggerCreate" and i >= 2 and words[i-1] == "=":
            creators[words[i-2], tuple(words[i+2:ends[i+1]])] += 1
    for _, kind, path, owner, fn, target, count in expected:
        args = (owner,",","c_playerAny",",","c_invalidDialogControlId",",","c_triggerControlEventTypeClick")
        if (kind!="Control" or path not in controls or re.sub(r"\[\d+\]$", "[i0]", target)!=path
                or subscriptions[args]!=1 or creators[owner, ('"'+fn+'"',)]!=1):
            raise ValueError(f"Invalid click registration for {target}")
        pattern = [t.text for t in tokens("EventDialogControl()=="+target)]
        body = bodies.get(fn, [])
        hits = sum(body[i:i+len(pattern)]==pattern and body[i+len(pattern):i+len(pattern)+1] in ([")"],["&&"],["||"],[";"])
                   for i, word in enumerate(body) if word=="EventDialogControl")
        if not hits or hits!=int(count):
            raise ValueError(f"Missing or changed click comparison for {target} in {fn}")
    return len(expected)
