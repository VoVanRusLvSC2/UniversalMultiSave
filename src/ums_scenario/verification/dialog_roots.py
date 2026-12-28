"""Cross-check startup-only trigger bindings after UMS rewrites the map."""
from collections import defaultdict
import json


def verify(words, rows):
    imported = [r.split("\t",1)[1] for r in rows if r.startswith("CursorImports50\t")]
    if imported:
        if len(imported)!=1:
            raise ValueError("Duplicate imported control cursor proof")
        data = json.loads(imported[0])
        verify_bindings(words, data)
        arities = {name: arity for name, provider, arity in data["imports"]
                   if name and provider and type(arity) is int and arity >= 0}
        if not arities or len(arities) != len(data["imports"]):
            raise ValueError("Invalid imported control cursor proof")
        verify_imports(words, arities)
    proofs = [r.split("\t", 1)[1] for r in rows if r.startswith("DialogRoots49\t")]
    entries = [r.split("\t") for r in rows if r.startswith("CursorStartup49\t")]
    if not proofs and not entries:
        return set()
    if len(proofs)!=1 or not entries:
        raise ValueError("Incomplete dialog creation proof")
    data = json.loads(proofs[0])
    verify_bindings(words,data)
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


def verify_bindings(words, data):
    callbacks = set(data["callbacks"])
    bindings = dict(data["bindings"])
    events = set(data["events"])
    if (not events or not events <= bindings.keys() or not data["creators"]
            or not set(data["creators"]) <= callbacks or not set(bindings.values()) <= callbacks):
        raise ValueError("Incomplete dialog creation roots")
    if (len(bindings)!=len(data["bindings"]) or len(set(bindings.values()))!=len(bindings)
            or len(events)!=len(data["events"])):
        raise ValueError("Duplicate dialog startup binding")
    assignments = {}
    definitions = set()
    handlers = set(bindings.values())
    actual = set()
    for i, word in enumerate(words):
        if word in callbacks and words[i+1:i+2]==["("] and i and words[i-1] in {"void","bool","int","fixed"}:
            close = i+2
            while close<len(words) and words[close]!=")":
                close+=1
            if words[close+1:close+2]==["{"]:
                if word in handlers and words[i-1]!="bool":
                    raise ValueError("Invalid startup callback type "+word)
                if word in definitions:
                    raise ValueError("Duplicate startup callback "+word)
                definitions.add(word)
        if word not in bindings:
            continue
        if words[i+1:i+2]==["="] and words[i+2:i+4]!=["TriggerCreate","("]:
            raise ValueError("Reassigned startup trigger "+word)
        if words[i+1:i+4] == ["=", "TriggerCreate", "("]:
            if word in assignments or words[i+4:i+6] != ['"'+bindings[word]+'"', ")"]:
                raise ValueError("Changed startup trigger "+word)
            assignments[word] = bindings[word]
        if i>=2 and words[i-1]=="(" and words[i-2].startswith("TriggerAddEvent"):
            if word in actual or words[i-2]!="TriggerAddEventMapInit" or words[i+1:i+2]!=[")"]:
                raise ValueError("Unexpected startup listener "+word)
            actual.add(word)
    if actual!=events or assignments!=bindings or definitions!=callbacks:
        raise ValueError("Missing startup listener or callback")


def verify_imports(words, arities):
    """Check all appearances, including nested calls inside worker arguments."""
    seen = set()
    for i, name in enumerate(words):
        if name not in arities:
            continue
        if words[i+1:i+2] != ["("]:
            raise ValueError("Escaped cursor dependency "+name)
        count = 0
        depth = 0
        empty = True
        for j in range(i+2, len(words)):
            token = words[j]
            if token == ")" and not depth:
                if empty and j != i+2:
                    raise ValueError("Empty cursor argument "+name)
                count += int(not empty)
                break
            if token == "," and not depth:
                if empty:
                    raise ValueError("Empty cursor argument "+name)
                count += 1
                empty = True
                continue
            empty = False
            if token in ("(", "["):
                depth += 1
            elif token in (")", "]"):
                depth -= 1
        else:
            raise ValueError("Unclosed cursor dependency "+name)
        if count != arities[name] or words[j+1:j+2] == ["{"]:
            raise ValueError("Changed imported cursor signature "+name)
        seen.add(name)
    if seen != arities.keys():
        raise ValueError("Missing imported control cursor call")
