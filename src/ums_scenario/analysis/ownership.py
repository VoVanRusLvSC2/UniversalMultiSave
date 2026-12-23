"""Prove GUI identities and handle ownership from executable token uses."""
from collections import Counter, defaultdict
from ..parser.lexer import tokens, pairs


def trigger_ids(root, source, inferred=None, revision=None):
    definitions = defaultdict(list)
    for node in root.findall("Element[@Type='Trigger']"):
        name = node.findtext("Identifier") or (inferred or {}).get(node.get("Id"))
        if name and len(name) == 16 and name.isalpha() and name.islower() and node.get("Id") and node.find("Disabled") is None:
            definitions["gt_" + name].append(node.get("Id"))
    if revision and "gt_" in source:
        import re
        if re.search(r"\bgt_[a-z]{16}\b",source):
            from ..frontend.storage import storage
            rows=storage(source) or ()
            names=Counter(path for path,kind,loops in rows if not loops and kind=="trigger")
            for path,count in names.items():
                if count==1 and path not in definitions and re.fullmatch("gt_[a-z]{16}",path):
                    definitions[path].append("script:"+revision+"/"+path)
    words = [t.text for t in tokens(source)]
    created = Counter()
    invalid = set()
    for i, name in enumerate(words):
        if name not in definitions:
            continue
        if words[i+1:i+2] == ["="]:
            if words[i+2:i+7] == ["TriggerCreate", "(", '"' + name + '_Func"', ")", ";"]:
                created[name] += 1
            else:
                invalid.add(name)
        if words[max(0,i-2):i] == ["TriggerDestroy", "("]:
            invalid.add(name)
    return {name: ids[0] for name, ids in definitions.items()
            if len(ids) == created[name] == 1 and name not in invalid}


def ownership(source, roots):
    """Only direct record arrays. Passing a whole record invalidates the proof."""
    ts = list(tokens(source))
    links = pairs(ts)
    words = [t.text for t in ts]
    escaped = set()
    uses = defaultdict(set)
    for i, base in enumerate(words):
        if base not in roots:
            continue
        if words[i+1:i+2] != ["["]:
            if not (i and words[i-1] == "]" and words[i+1:i+2] == [";"]):
                escaped.add(base)
            continue
        end = links[i+1]
        if words[end+1:end+2] != ["."]:
            escaped.add(base)
            continue
        path = base + "[]." + words[end+2]
        tail = words[end+3:end+8]
        idx = words[i+2:end]
        mode = "other"
        if tail == ["=", "BankLastCreated", "(", ")", ";"]:
            mode = "external"
        elif tail[:3] == ["=", "c_timerWindowNone", ";"]:
            mode = "none"
        elif words[max(0,i-2):i] == ["UMSD_Destroy", "("] and tail[:2] == [")", ";"]:
            mode = "close"
        elif len(idx) == 4 and idx[:2] == ["udIndex","["] and idx[-1] == "]":
            if tail == ["=", "udWindow", "[", idx[2], "]"]:
                mode = "bind"
            elif idx[2] == "i" and tail[:3] == ["=", "id", ";"]:
                mode = "link"
            elif idx[2] == "i" and tail == ["==","udWindow","[","i","]"]:
                mode = "check"
        uses[path].add(mode)
    result = {}
    for path, modes in uses.items():
        if path.split("[",1)[0] in escaped:
            continue
        if modes == {"external"}:
            result[path] = ("bank", "ExternalBank", "Write-only cache of a map-owned bank")
        if {"link","bind","check"} <= modes <= {"link","bind","check","none","close"}:
            result[path] = ("TimerWindow", "TimerRegistry", "Countdown recreates and rebinds the window")
    return result
