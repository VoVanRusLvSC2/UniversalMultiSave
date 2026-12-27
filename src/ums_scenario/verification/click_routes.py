"""Audit wildcard listeners and literal click comparisons across recreation."""
from collections import Counter
import re

from ..frontend.recovery_ast import index
from ..parser.lexer import tokens


def indexed_path(target):
    axes = iter(range(target.count("[")))
    return re.sub(r"\[(?:\w+|(?:EventPlayer|IntLoopCurrent|IntLoopCurrentDeprecated)\(\))\]", lambda _: f"[i{next(axes)}]", target)


def describe(source, triggers, controls, report, projected=()):
    facts = index(source).get("widgets", {})
    listeners, tests = facts.get("clicks", ((), ()))
    hover = _hover_routes(facts, triggers)
    for key, direction in (("indexedClicks","Forward"),("reverseClicks","Reverse")):
        for (fn,target),count in sorted(Counter(map(tuple,facts.get(key,()))).items()):
            path = indexed_path(target)
            if fn in hover and path in projected and path in controls:
                owner,event=hover[fn]
                report.append(f"ProjectedPointer49\tControl\t{path}\t{owner}\t{fn}\t{target}\t{count}\t{event}\t{direction}")
    owners = {triggers[t]: t for t, count in Counter(listeners).items() if count == 1 and t in triggers}
    for (fn, field, slot), count in sorted(Counter(map(tuple, tests)).items()):
        path = field + ("[i0]" if slot else "")
        # Forward scalar comparisons only appear in the literal collector.
        # Constant array indices are already handled by indexedClicks above.
        if not slot and fn in hover and path in projected and path in controls:
            owner, event = hover[fn]
            report.append(f"ProjectedPointer49\tControl\t{path}\t{owner}\t{fn}\t{field}\t{count}\t{event}\tForward")
        if fn not in owners or path not in controls:
            continue
        target = field + ("["+slot+"]" if slot else "")
        report.append(f"ClickRoute48\tControl\t{path}\t{owners[fn]}\t{fn}\t{target}\t{count}")


    for (fn, target), count in sorted(Counter(map(tuple, facts.get("indexedClicks", ()))).items()):
        path = indexed_path(target)
        if fn not in owners or path not in projected or re.fullmatch(r"[\w.]+\[\d+\]", target):
            continue
        report.append(f"IndexedClick49\tControl\t{path}\t{owners[fn]}\t{fn}\t{target}\t{count}")
    for (fn, target), count in sorted(Counter(map(tuple, facts.get("reverseClicks", ()))).items()):
        path = indexed_path(target)
        if fn in owners and path in projected:
            report.append(f"ReverseClick49\tControl\t{path}\t{owners[fn]}\t{fn}\t{target}\t{count}")
    for (fn,target), count in sorted(Counter(map(tuple, facts.get("excludedClicks", ()))).items()):
        path = indexed_path(target)
        if fn in owners and path in projected:
            report.append(f"ExcludedClick49\tControl\t{path}\t{owners[fn]}\t{fn}\t{target}\t{count}")
    for (fn,target,alias), count in sorted(Counter(map(tuple, facts.get("localClicks", ()))).items()):
        path = indexed_path(target)
        if fn in owners and path in projected:
            report.append(f"LocalClick49\tControl\t{path}\t{owners[fn]}\t{fn}\t{target}\t{count}\t{alias}")
    helpers = {name:(param,caller,arg) for name,param,caller,arg in facts.get("clickPredicates", ())}
    for (fn,target), count in sorted(Counter(map(tuple, facts.get("indexedClicks", ()))).items()):
        path = indexed_path(target)
        if fn not in helpers or fn in owners or path not in projected:
            continue
        param, caller, arg = helpers[fn]
        if caller in owners and target.endswith("["+param+"]") and target.count("[")==1:
            report.append(f"PredicateClick49\tControl\t{path}\t{owners[caller]}\t{fn}\t{target}\t{count}\t{caller}\t{arg}")
    literal = set(map(tuple, tests))
    for fn, field, axis, dest, first, last, op, bound in facts.get("clickSelections", ()):
        path = field+"[i0]"
        if fn not in owners or path not in controls or last-first >= len(literal):
            continue
        if all((fn, field, str(i)) in literal for i in range(first,last+1)):
            report.append(f"ClickSelection48\tControl\t{path}\t{owners[fn]}\t{fn}\t{axis}\t{dest}\t{first}\t{last}\t{op}\t{bound}")


def describe_children(source, triggers, children, report):
    """Fixed scalar children can be selected by clicks, check changes or both."""
    facts = index(source).get("widgets", {})
    listeners, tests = facts.get("clicks", ((), ()))
    hover = _hover_routes(facts, triggers)
    for (fn, field, slot), count in sorted(Counter(map(tuple, tests)).items()):
        if not slot and field in children and fn in hover:
            owner, event = hover[fn]
            report.append(f"ChildPointer50\tControl\t{field}\t{owner}\t{fn}\t{field}\t{count}\t{event}\tForward")
    click_owners = {triggers[t]: t for t, count in Counter(listeners).items() if count==1 and t in triggers}
    for (fn,target,alias), count in sorted(Counter(map(tuple, facts.get("localClicks", ()))).items()):
        if target in children and fn in click_owners and "[" not in target:
            report.append(f"LocalClick49\tControl\t{target}\t{click_owners[fn]}\t{fn}\t{target}\t{count}\t{alias}")
    for category, names in (("ChildClick49", listeners), ("ChildChecked49", facts.get("checkedListeners", ()))):
        owners = {triggers[t]: t for t, count in Counter(names).items() if count == 1 and t in triggers}
        for (fn, field, slot), count in sorted(Counter(map(tuple, tests)).items()):
            if not slot and field in children and fn in owners:
                report.append(f"{category}\tControl\t{field}\t{owners[fn]}\t{fn}\t{field}\t{count}")


def verify_click_routes(stream, ends, rows):
    """Match the callback and exact field in the packed script, including the index."""
    expected = [r.split("\t") for r in rows if r.startswith("ClickRoute48\t")]
    expected.extend(r.split("\t") for r in rows if r.startswith(("CheckedRoute49\t","RegisteredClick49\t","RegisteredChecked49\t","RegisteredSelection50\t")))
    expected.extend(r.split("\t") for r in rows if r.startswith(("IndexedClick49\t","ReverseClick49\t","ExcludedClick49\t")))
    expected.extend(r.split("\t") for r in rows if r.startswith(("ChildClick49\t","ChildChecked49\t","ProjectedChecked49\t")))
    expected.extend(r.split("\t") for r in rows if r.startswith("SelectorClick49\t"))
    selector_paths = {r.split("\t")[2] for r in rows if r.startswith("SelectorArray49\t")}
    selections = [r.split("\t") for r in rows if r.startswith("ClickSelection48\t")]
    loop_paths = {r.split("\t")[2] for r in rows if r.startswith(("LoopRepair50\tControl\t", "LayerRow50\tControl\t"))}
    # A generation-stamped array of windows owns a distinct child in each
    # cell. Dynamic pointer operands are valid only for this exact axis.
    owners = {r.split("\t")[2]:r.split("\t")[3] for r in rows if r.startswith("WidgetPreflight\t")}
    for row in rows:
        if row.startswith("IndexedWidget48\t"):
            _,child,parent,maker,*_ = row.split("\t")
            if (maker=="libNtve_gf_CreateDialogItemButton" and child.endswith("[i0]")
                    and parent.endswith("[i0]") and owners.get(child)==parent and owners.get(parent)=="-"):
                loop_paths.add(child)
    pointer = {}
    aliases = {}
    predicates = {}
    for line in rows:
        if line.startswith(("RegisteredPointer49\t","ProjectedPointer49\t","ChildPointer50\t")):
            *entry,event,direction=line.split("\t")
            projected = entry[0] in {"ProjectedPointer49","ChildPointer50"}
            if len(entry)!=7 or (projected and event=="Click") or (not projected and "+" in event):
                raise ValueError("Invalid pointer subscription")
            if (event not in {"Click","MouseEnter","MouseExit","MouseEnter+MouseExit"} or direction not in {"Forward","Reverse"}
                    or entry[2]!=(indexed_path(entry[5]) if projected or entry[2] in loop_paths else entry[5]) or tuple(entry) in pointer):
                raise ValueError("Invalid registered pointer route")
            pointer[tuple(entry)]=(event,direction)
            expected.append(entry)
        if line.startswith("LocalClick49\t"):
            *entry, alias = line.split("\t")
            aliases[entry[4],entry[5]] = alias
            expected.append(entry)
        if line.startswith("PredicateClick49\t"):
            route,role,path,owner,fn,target,count,caller,arg = line.split("\t")
            predicates[fn,target] = caller,arg
            expected.append([route,role,path,owner,fn,target,count])
    if selections and not expected:
        raise ValueError("Missing click selection comparisons")
    if not expected:
        return 0
    controls = {r.split("\t")[2] for r in rows if r.startswith("LiveControl48\tControl\t")}
    registered = {r.split("\t")[2] for r in rows if r.startswith("RegisteredControl49\tControl\t")}
    words = [token.text for token in stream]
    attached_handles = {r.split("\t")[2] for r in rows if r.startswith("AttachedButton50\tControl\t")}
    child_handles = {r.split("\t")[2] for r in rows if r.startswith("ChildPresence48\tControl\t")}
    callbacks = {r[4] for r in expected} | {caller for caller,_ in predicates.values()}
    wrapped = {"umsScriptBody_"+r[4] for r in expected if r[0] in {"RegisteredClick49","RegisteredChecked49","RegisteredPointer49","RegisteredSelection50"}}
    signatures = {}
    bodies = {}
    workers = {}
    subscriptions = Counter()
    creators = Counter()
    for i, word in enumerate(words[:-1]):
        if words[i+1] != "(":
            continue
        if re.fullmatch(r"(?:UMSW_Run|UMSX_Action)\d+", word) and i and words[i-1]=="bool":
            start = ends[i+1]+1
            if words[start]=="{":
                if word in workers:
                    raise ValueError(f"Duplicate click worker {word}")
                workers[word] = words[start+1:ends[start]]
        if (word in callbacks or word in wrapped) and i and words[i-1] == "bool":
            start = ends[i+1]+1
            if words[start] == "{":
                if word in bodies:
                    raise ValueError(f"Duplicate click callback {word}")
                signatures[word] = words[i+2:start-1]
                bodies[word] = words[start+1:ends[start]]
        if word in ("UMSX_TriggerAddEventDialogControl", "TriggerAddEventDialogControl"):
            subscriptions[tuple(words[i+2:ends[i+1]])] += 1
        if word == "TriggerCreate" and i >= 2 and words[i-1] == "=":
            creators[words[i-2], tuple(words[i+2:ends[i+1]])] += 1
    for route, kind, path, owner, fn, target, count in expected:
        args = (owner,",","c_playerAny",",","c_invalidDialogControlId",",","c_triggerControlEventTypeClick")
        if route=="RegisteredSelection50":
            args = (*args[:-1], "c_triggerControlEventTypeSelectionChanged")
        if route in {"CheckedRoute49","ChildChecked49","ProjectedChecked49","RegisteredChecked49"}:
            args = (*args[:-1], "c_triggerControlEventTypeChecked")
        resolved = indexed_path(target) if route in {"LocalClick49","IndexedClick49","ReverseClick49","ExcludedClick49","ProjectedChecked49","PredicateClick49"} else re.sub(r"\[\d+\]$", "[i0]", target)
        allowed = child_handles if route in {"ChildClick49","ChildChecked49","ChildPointer50"} else controls
        if route in {"RegisteredPointer49","ProjectedPointer49","ChildPointer50"}:
            event,direction=pointer[route,kind,path,owner,fn,target,count]
            if route in {"ChildPointer50","ProjectedPointer49"}:
                if route=="ChildPointer50" and ("[" in target or direction!="Forward"):
                    raise ValueError(f"Invalid scalar child hover for {target}")
                expected_pair = Counter((*args[:-1],"c_triggerControlEventType"+e) for e in event.split("+"))
                actual_pair = Counter({k:v for k,v in subscriptions.items() if k and k[0]==owner})
                if expected_pair!=actual_pair:
                    raise ValueError(f"Incomplete or duplicated hover pair for {target}")
                event=event.split("+")[0]
            args=(*args[:-1],"c_triggerControlEventType"+event)
            resolved=indexed_path(target) if route=="ProjectedPointer49" or path in loop_paths else target
        if route=="RegisteredChecked49" and indexed_path(target)==indexed_path(path):
            resolved=path
        if route in {"RegisteredClick49","RegisteredChecked49","RegisteredPointer49","RegisteredSelection50"}:
            allowed = registered
        if route=="SelectorClick49":
            resolved = indexed_path(target)
            allowed = selector_paths
        if route=="LocalClick49" and path in attached_handles:
            allowed = attached_handles
        if route=="LocalClick49" and path in child_handles:
            allowed = child_handles
        if route=="PredicateClick49":
            caller, arg = predicates[fn,target]
            parent = bodies.get(caller, [])
            dispatch = [workers[w] for j,w in enumerate(parent) if w in workers and
                        w.startswith("UMSX_Action") and parent[j+1:j+4]==["(",")",";"]]
            call = [t.text for t in tokens(fn+"("+arg+")")]
            direct = sum(body[j:j+len(call)]==call for body in [parent,*dispatch]
                         for j,w in enumerate(body) if w==fn)
            if (direct!=1 or len(dispatch)>1 or sum(w==fn and words[j-1]!="bool" for j,w in enumerate(words))!=1
                    or '"'+fn+'"' in words):
                raise ValueError(f"Unverified click predicate {fn}")
            fn_owner = caller
        else:
            fn_owner = fn
        if (kind!="Control" or path not in allowed or resolved!=path
                or subscriptions[args]!=1 or creators[owner, ('"'+fn_owner+'"',)]!=1):
            raise ValueError(f"Invalid click registration for {target}")
        reverse = route=="ReverseClick49" or (route in {"RegisteredPointer49","ProjectedPointer49","ChildPointer50"} and direction=="Reverse")
        operator = "!=" if route=="ExcludedClick49" else "=="
        pattern = _comparison("EventDialogControl()", target, reverse, operator)
        body = bodies.get(fn, [])
        # Includes can place the original callback behind a load-time
        # pause guard. A matching name alone cannot prove dispatch.
        inner = "umsScriptBody_"+fn
        if route in {"RegisteredClick49","RegisteredChecked49","RegisteredPointer49","RegisteredSelection50"} and inner in bodies:
            signature = signatures.get(fn, [])
            if (len(signature)!=5 or signature[0]!="bool" or signature[2:4]!=[",","bool"]
                    or signatures[inner]!=signature or body!=[
                        "if","(","UMSX_Held","(",")",")","{","return","false",";","}",
                        "return",inner,"(",signature[1],",",signature[4],")",";"]):
                raise ValueError(f"Changed registered click wrapper for {fn}")
            body=bodies[inner]
        if route == "LocalClick49":
            alias = aliases[fn,target]
            dispatch = [w for j,w in enumerate(body) if w in workers and body[j+1:j+4]==["(",")",";"]]
            hits = _local_hits(body, alias, target)
            for name in dispatch:
                if name.startswith("UMSX_Action"):
                    hits += _local_hits(workers[name], alias, target)
                elif name.startswith("UMSW_Run"):
                    hits += _resumed_local_hits(workers[name], owner, alias, target)
            if len(dispatch)>1 or not hits or hits!=int(count):
                raise ValueError(f"Changed local click dispatch for {target} in {fn}")
            continue
        hits = sum(body[i:i+len(pattern)]==pattern and body[i+len(pattern):i+len(pattern)+1] in ([")"],["&&"],["||"],[";"])
                   for i, word in enumerate(body) if word==pattern[0] and (not reverse or _left_boundary(body,i)))
        hits += _continued_hits(body, workers, owner, target, reverse, operator)
        if not hits or hits!=int(count):
            raise ValueError(f"Missing or changed click comparison for {target} in {fn}")
    for row in selections:
        _verify_selection(row, expected, bodies, workers)
    return len(expected)


def _comparison(cursor, target, reverse, operator):
    expr = target+operator+cursor if reverse else cursor+operator+target
    return [t.text for t in tokens(expr)]


def _left_boundary(words, i):
    return i==0 or words[i-1] in {"(", "&&", "||", "return", "=", ","}


def _continued_hits(body, workers, owner, target, reverse=False, operator="=="):
    """Count action-side comparisons only in a directly dispatched continuation."""
    calls = [word for i, word in enumerate(body)
             if word in workers and body[i+1:i+4] == ["(", ")", ";"]]
    if len(calls) != 1:
        return 0
    worker = workers[calls[0]]
    direct = calls[0].startswith("UMSX_Action")
    cursor = "EventDialogControl()" if direct else "uwEventDialogControl"
    if not direct and "[EventPlayer()]" in target:
        target = target.replace("[EventPlayer()]","[uwEventPlayer]")
    pattern = _comparison(cursor, target, reverse, operator)
    hits = [i for i, word in enumerate(worker) if word == pattern[0]
            and (not reverse or _left_boundary(worker,i)) and worker[i:i+len(pattern)] == pattern
            and worker[i+len(pattern):i+len(pattern)+1] in ([")"], ["&&"], ["||"], [";"])]
    if direct or not hits:
        return len(hits)
    # The resume path must read the same slot that the initial call populated.
    prefix = "".join(worker[:hits[0]])
    slot = re.search(r"uwEventDialogControl=(uwDatacontrol\d+)\[uwSlot\];", prefix)
    if (not slot or f"uwParent=UMSW_Parent({owner},uwSlot);" not in prefix
            or prefix.count("uwEventDialogControl=EventDialogControl();") != 1
            or f"{slot[1]}[uwSlot]=uwEventDialogControl;" not in "".join(worker)):
        raise ValueError(f"Broken click context for {target}")
    if "[uwEventPlayer]" in target:
        player = re.search(r"uwEventPlayer=(uwDataplayer\d+)\[uwSlot\];", prefix)
        if (not player or prefix.count("uwEventPlayer=EventPlayer();")!=1 or
                f"{player[1]}[uwSlot]=uwEventPlayer;" not in "".join(worker)):
            raise ValueError(f"Broken click player for {target}")
    return len(hits)


def _verify_selection(row, expected, bodies, workers):
    """Match the actual dispatch target, including a generated wait worker."""
    _, kind, path, owner, fn, axis, dest, first, last, op, bound = row
    field = path.removesuffix("[i0]")
    low, high = int(first), int(last)
    literals = {r[5] for r in expected if r[1:5]==[kind,path,owner,fn]}
    if (kind!="Control" or low<0 or high<low or high-low>=len(literals) or op not in ("<","<=")
            or any(f"{field}[{i}]" not in literals for i in range(low,high+1))):
        raise ValueError(f"Uncovered click selection for {path}")
    callback = bodies[fn]
    calls = [name for name in callback if name in workers]
    if len(calls)>1:
        raise ValueError(f"Ambiguous click worker for {path}")
    body = workers[calls[0]] if calls else callback
    cursor = "uwEventDialogControl" if calls and calls[0].startswith("UMSW_Run") else "EventDialogControl()"
    def locate(expr):
        part = [t.text for t in tokens(expr)]
        hits = [i for i,t in enumerate(body) if t==part[0] and body[i:i+len(part)]==part]
        if len(hits)!=1:
            raise ValueError(f"Changed click selection for {path}: {expr}")
        return hits[0]
    limit = str(high + (op=="<"))
    if bound != limit:
        locate(f"const int {bound}={limit};")
    start = locate(f"{axis}={first};")
    check = locate(f"{axis}{op}{bound}")
    step = locate(f"{axis}+=1)")
    match = locate(f"{cursor}=={field}[{axis}]")
    assign = locate(f"{dest}={axis};")
    if calls and locate("uwEventDialogControl=EventDialogControl();") >= match:
        raise ValueError(f"Late event capture for {path}")
    # The assignment must still be inside the matching condition, which
    # itself must be inside the loop, not merely later in the function.
    stack, close = [], {}
    for i, word in enumerate(body):
        if word in ("(", "{"):
            stack.append(i)
        elif word in (")", "}"):
            close[stack.pop()] = i
    def nested(keyword, test, action):
        for i in range(test-1, -1, -1):
            if body[i]!=keyword or body[i+1]!="(":
                continue
            end = close[i+1]
            if i+1 < test < end and body[end+1]=="{" and end+1 < action < close[end+1]:
                return end
        return -1
    if (not start < check < step < match < assign or nested("for",check,assign)!=step+len(list(tokens(f'{axis}+=1')))
            or nested("if",match,assign)<0):
        raise ValueError(f"Reordered click selection for {path}")


# Both direct and resumed dispatches can reference fixed slots. Player
# lookups after a wait require the original event player in the same frame.
_LOCAL_TARGET = r"[a-zA-Z_]\w*(?:\.\w+)*(?:\[(?:0|[1-9]\d*)\])?"


def _local_hits(words, alias, target):
    """Follow only contiguous else-if arms, skipping each taken block."""
    if sum(words[i:i+3]==["int",alias,";"] for i,w in enumerate(words) if w=="int")!=1:
        return 0
    start = [alias,"=","EventDialogControl","(",")",";"]
    hits = 0
    for i,w in enumerate(words):
        if w!=alias or words[i:i+6]!=start or not i or words[i-1] not in {";","{","}"}:
            continue
        j = i+6
        while words[j:j+4]==["if","(",alias,"=="]:
            end = j+5
            while words[end:end+1]==["."]:
                end += 2
            if words[end:end+5]==["[","EventPlayer","(",")","]"]:
                end += 5
            elif words[end:end+1]==["["] and words[end+2:end+3]==["]"] and words[end+1].isdecimal():
                end += 3
            arm = "".join(words[j+4:end])
            if (not re.fullmatch(_LOCAL_TARGET, arm) and not re.fullmatch(r"[a-zA-Z_]\w*\[EventPlayer\(\)\]", arm)
                    or words[end:end+2]!=[")","{"]):
                break
            hits += target==arm
            j = end+2
            depth = 1
            while depth and j<len(words):
                depth += (words[j]=="{")-(words[j]=="}")
                j += 1
            if words[j:j+1]!=["else"]:
                break
            j += 1
    return hits


def _resumed_local_hits(words, owner, alias, target):
    """Match the compiler's guarded switch and the event frame it resumes from."""
    player_target = re.fullmatch(r"[a-zA-Z_]\w*\[EventPlayer\(\)\]", target)
    if not (player_target or re.fullmatch(_LOCAL_TARGET, target)) or words.count(alias)<2:
        return 0
    code = " ".join(words)
    assignments = [j for j,w in enumerate(words) if w==alias and words[j+1:j+2]==["="]]
    initial = [j for j in assignments if words[j+2:j+4]==["uwEventDialogControl",";"]]
    if len(initial)!=1 or code.count(f"int {alias} ;")!=1:
        return 0
    start = initial[0]
    prefix = "".join(words[:start])
    slot = re.search(r"uwEventDialogControl=(uwDatacontrol\d+)\[uwSlot\];", prefix)
    if (not slot or f"uwParent=UMSW_Parent({owner},uwSlot);" not in prefix
            or prefix.count("uwEventDialogControl=EventDialogControl();")!=1
            or f"{slot[1]}[uwSlot]=uwEventDialogControl;" not in "".join(words)
            or sum(w=="uwEventDialogControl" and words[i+1:i+2]==["="] for i,w in enumerate(words))!=2):
        return 0
    selector = _LOCAL_TARGET
    if player_target:
        # Validate both slot columns before matching the generated branch.
        # A current-player query on resume would select a different button.
        player = re.search(r"uwEventPlayer=(uwDataplayer\d+)\[uwSlot\];", prefix)
        if (not player or prefix.count("uwEventPlayer=EventPlayer();")!=1 or
                sum(w=="uwEventPlayer" and words[i+1:i+2]==["="] for i,w in enumerate(words))!=2):
            return 0
        def stores(field, var):
            return [i for i,w in enumerate(words) if w==field and
                    words[i+1:i+7]==["[","uwSlot","]","=",var,";"]]

        seats = stores(player[1],"uwEventPlayer")
        clicks = stores(slot[1],"uwEventDialogControl")
        if not seats or len(seats)!=len(clicks) or any(abs(a-b)!=7 for a,b in zip(seats,clicks)):
            return 0
        target = target.replace("[EventPlayer()]","[uwEventPlayer]")
        selector = r"[a-zA-Z_]\w*\[uwEventPlayer\]"
    for j in assignments:
        if j==start:
            continue
        field = words[j+2]
        if (j>start or not re.fullmatch(r"uwDatacontrol\d+",field) or field==slot[1]
                or words[j+3:j+7]!=["[","uwSlot","]",";"]
                or f"{field}[uwSlot]={alias};" not in "".join(words)):
            return 0
    # Consume only generated pc guards and chained else-if arms. A statement
    # between the cursor assignment and the switch invalidates the proof.
    j = start+4
    if words[j:j+2]==["}","if"]:
        end = next((k for k in range(j,min(j+18,len(words))) if words[k]=="{"),None)
        if end is None or not re.fullmatch(
                r"\}if\(uwPc==0\|\|(?:false|\(uwPc>=\d+&&uwPc<=\d+\))\)", "".join(words[j:end])):
            return 0
        j = end+1
    hits = 0
    while words[j:j+2]==["if","("]:
        try:
            end = words.index("{",j+2)
        except ValueError:
            return 0
        arm = re.fullmatch(r"if\((?:false|\(uwPc>=\d+&&uwPc<=\d+\))\|\|\(uwPc==0&&\("+
                           re.escape(alias)+r"==("+selector+r")\)\)\)", "".join(words[j:end]))
        if not arm:
            return 0
        hits += arm[1]==target
        depth = 1
        j = end+1
        while depth and j<len(words):
            depth += (words[j]=="{")-(words[j]=="}")
            j += 1
        if words[j:j+1]!=["else"]:
            break
        j += 1
    return hits


def _hover_routes(facts, triggers):
    # Hover subscriptions survive reconstruction only if they resolve the
    # current slot at dispatch, instead of subscribing to a historical ID.
    events = facts.get("pointerListeners", ())
    callbacks = Counter(triggers.values())
    totals = dict(facts.get("subscriptionCounts", ()))
    by_owner = {}
    for owner,event in events:
        by_owner.setdefault(owner, []).append(event)
    hover = {}
    for owner, kinds in by_owner.items():
        fn = triggers.get(owner)
        if not fn or callbacks[fn]!=1 or totals.get(owner)!=len(kinds):
            continue
        # Both hover directions may deliberately share one comparison
        # body. Count its predicates once and verify both subscriptions.
        if len(set(kinds))==len(kinds) and set(kinds) <= {"MouseEnter","MouseExit"}:
            hover[fn] = owner, "+".join(sorted(kinds))
    return hover
