"""Cross-check startup-only trigger bindings after UMS rewrites the map."""
from collections import defaultdict
import json


def verify(words, rows):
    proofs = [r.split("\t", 1)[1] for r in rows if r.startswith("DialogRoots49\t")]
    entries = [r.split("\t") for r in rows if r.startswith("CursorStartup49\t")]
    if not proofs and not entries:
        return set()
    if len(proofs)!=1 or not entries:
        raise ValueError("Incomplete dialog creation proof")
    data = json.loads(proofs[0])
    callbacks = set(data["callbacks"])
    bindings = dict(data["bindings"])
    events = set(data["events"])
    if (not events or not events <= bindings.keys() or not data["creators"]
            or not set(data["creators"]) <= callbacks or not set(bindings.values()) <= callbacks):
        raise ValueError("Incomplete dialog creation roots")
    assignments = {}
    actual = set()
    for i, word in enumerate(words):
        if word not in bindings:
            continue
        if words[i+1:i+4] == ["=", "TriggerCreate", "("]:
            if word in assignments or words[i+4:i+6] != ['"'+bindings[word]+'"', ")"]:
                raise ValueError("Changed startup trigger "+word)
            assignments[word] = bindings[word]
        if i>=2 and words[i-1]=="(" and words[i-2].startswith("TriggerAddEvent"):
            if words[i-2]!="TriggerAddEventMapInit":
                raise ValueError("Unexpected startup listener "+word)
            actual.add(word)
    if actual!=events or assignments!=bindings:
        raise ValueError("Missing startup listener or callback")
    guards = {r.split("\t")[2]:r.split("\t")[3] for r in rows if r.startswith("CursorGuard49\t")}
    dependencies = defaultdict(set)
    for row in rows:
        if row.startswith("CursorDependency49\t"):
            _, _, child, call, provider, _ = row.split("\t")
            if provider not in {"ambiguous", "unresolved"}:
                dependencies[child].add(call)
    owners = {r.split("\t")[2] for r in rows if r.startswith("CursorOwner49\t")}
    result = set()
    for _, kind, child, parent, calls in entries:
        if (kind!="Control" or guards.get(child)!=parent or not calls
                or set(calls.split(",")) != dependencies[child] or child in result):
            raise ValueError("Incomplete startup cursor dependencies "+child)
        result.add(child)
    return result & owners
