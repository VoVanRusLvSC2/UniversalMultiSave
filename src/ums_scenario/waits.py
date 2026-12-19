"""Compile resumable call frames and wait continuations."""

import hashlib
import re
import xml.etree.ElementTree as ET

from .films import instrument, pin_fields
from .source import PATH, TYPES, arguments, block, clean, fields, gui_order
from .templates import galaxy

# The native trigger still owns its wait. Only parked invocations need a frame.
# Slot zero means an ordinary entry. A generation invalidates obsolete sleepers.
WAIT_RUNTIME = galaxy("WaitRuntime")


def wait_tree(body):
    """Parse editor-generated line blocks. Reject ambiguous custom statements."""
    stack = [[]]
    count = 0
    for raw, masked in zip(body.splitlines(), clean(body).splitlines()):
        line = raw.strip()
        token = masked.strip()
        if not token:
            continue
        if token == "}":
            if len(stack) == 1:
                raise ValueError("unbalanced closing brace")
            stack.pop()
        elif token.endswith("{"):
            if not re.match(r"^(?:if |else if |else |for |while )", token):
                raise ValueError("nonstandard block")
            children = []
            stack[-1].append((line[:-1].strip(), children))
            stack.append(children)
        elif re.fullmatch(r"(?:UMS_FilmCampaign\(.*\)|UMSW_EndFilm\(.*\));", token):
            count += 1
            stack[-1].append((count, ("film", line)))
        elif re.fullmatch(r"Wait\s*\(.*,\s*c_time(?:Game|Real)\s*\);", token):
            count += 1
            delay = line[line.index("(") + 1 : line.rindex(",")]
            stack[-1].append((count, ("real", delay) if "c_timeReal" in token else delay))
        elif re.fullmatch(r"if .*\{ (break|continue); \}", token):
            stack[-1].append(line)
        elif re.search(r"\bWait\s*\(|[{}]", token) or not token.endswith(";"):
            raise ValueError("non-game wait or multiline statement " + token[:65])
        else:
            stack[-1].append(line)
    if len(stack) != 1 or not count:
        raise ValueError("incomplete trigger")
    return stack[0], count


def sites(nodes):
    """Collect all wait IDs inside a branch or loop."""
    for node in nodes:
        if isinstance(node, str):
            continue
        if isinstance(node[0], int):
            yield node[0]
        else:
            yield from sites(node[1])


def ranges(nodes):
    """Produce a side-effect-free membership check for a contiguous subtree."""
    numbers = list(sites(nodes))
    return f"(uwPc>={numbers[0]} && uwPc<={numbers[-1]})" if numbers else "false"


def guard_header(head, children):
    """Bypass a saved branch's condition only during re-entry."""
    if head == "else":
        return head
    start = head.index("(")
    end = head.rindex(")")
    condition = head[start + 1 : end]
    if head.startswith("for "):
        init, test, update = condition.split(";")
        if init.strip():
            raise ValueError("embedded loop initializer")
        test = test.strip() or "true"
        return f"for (; {ranges(children)} || (uwPc==0 && ({test})); {update.strip()})"
    return head[:start] + "(" + ranges(children) + " || (uwPc==0 && (" + condition + ")))"


def wait_locals(pre, actions):
    """Capture only values that can cross a wait, including loop indices."""
    variables = []
    constants = []
    repeated = []
    stack = []
    for line in clean(actions).splitlines():
        if line.strip().endswith("{"):
            stack.append([line])
        elif line.strip() == "}":
            part = "\n".join(stack.pop())
            if part.strip().startswith(("for ", "while ")) and re.search(
                r"\b(?:Wait|UMS_FilmCampaign|UMSW_EndFilm)\(", part
            ):
                repeated.append(part)
        for group in stack:
            group.append(line)
    active = clean(actions)
    waits = [m.start() for m in re.finditer(r"\b(?:Wait|UMS_FilmCampaign|UMSW_EndFilm)\(", active)]
    for line in pre.splitlines():
        line = line.strip()
        if not line or line.startswith("//"):
            continue
        if line.startswith("const "):
            constants.append(line)
            continue
        match = re.fullmatch(r"(\w+)(?:\[(\d+)\])?\s+(\w+);", line)
        if not match:
            raise ValueError("custom local declaration")
        kind, size, name = match.groups()
        constants.append(line)
        test = r"\b" + name + r"\b"
        uses = [m.start() for m in re.finditer(test, active)]
        if not uses:
            continue
        if not any(uses[0] < pos < uses[-1] for pos in waits) and not any(
            re.search(test, b) for b in repeated
        ):
            continue
        if kind not in TYPES and kind != "playergroup":
            raise ValueError("live " + kind + " local")
        if size and int(size) > 64:
            raise ValueError("large local array")
        if size:
            variables.extend((kind, name + f"[{i}]") for i in range(int(size)))
        else:
            variables.append((kind, name))
    return constants, variables


def render_waits(nodes, owner, trigger, fields, indent="    "):
    """Skip completed statements until the saved wait, then continue normally."""
    result = []
    pending = []

    def emit(line):
        result.append(indent + line)

    def flush():
        if pending:
            emit("if (uwPc==0) {")
            for line in pending:
                emit("    " + line)
            emit("}")
            pending.clear()

    i = 0
    while i < len(nodes):
        node = nodes[i]
        i += 1
        if isinstance(node, str):
            pending.append(node)
            if re.fullmatch(r"TriggerExecute\(.+,\s*true\);", clean(node)):
                pending.append("if (uwEntry!=uwEpoch) { return true; }")
            continue
        flush()
        head, body = node
        if isinstance(head, int):
            emit(f"if (uwPc=={head}) {{ uwPc=0; }}")
            emit("else if (uwPc==0) {")
            real = isinstance(body, tuple) and body[0] == "real"
            film = isinstance(body, tuple) and not real
            if real:
                body = body[1]
            if film:
                emit("    uwDelay=0.0;")
            else:
                emit(f"    uwDelay={body};")
            emit(f"    uwSlot=UMSW_Park({owner},{head},uwDelay,{trigger});")
            emit("    if (uwSlot>0) {")
            if real:
                emit(
                    "        uwReal[uwSlot]=true; uwDeadline[uwSlot]=TimerGetElapsed(uwClock)+uwDelay;"
                )
            for name, array in fields:
                emit(f"        {array}[uwSlot]={name};")
            if film:
                if body[1].startswith("UMSW_EndFilm("):
                    expr = body[1][len("UMSW_EndFilm(") : -2]
                    emit(f"        uwFilm[uwSlot]=UMS_FilmSlot({expr});")
                else:
                    emit("        uwFilm[uwSlot]=16;")
            emit("    }")
            if film:
                emit("    uwGeneration=uwEpoch;")
                if body[1].startswith("UMSW_EndFilm("):
                    emit(f"    if ({expr}!=c_cutsceneNone) {{ WaitForCutsceneToEnd({expr}); }}")
                else:
                    emit("    " + body[1])
                emit("    if (!UMSW_EndBlock(uwSlot,uwGeneration)) { return true; }")
            else:
                emit("    if (!UMSW_Sleep(uwSlot,uwDelay)) { return true; }")
            emit("}")
            continue
        chain = [node]
        if head.startswith("if "):
            while (
                i < len(nodes)
                and isinstance(nodes[i], tuple)
                and str(nodes[i][0]).startswith("else")
            ):
                chain.append(nodes[i])
                i += 1
        emit("if (uwPc==0 || " + ranges(chain) + ") {")
        for label, children in chain:
            emit("    " + guard_header(label, children) + " {")
            result.extend(render_waits(children, owner, trigger, fields, indent + "        "))
            emit("    }")
        emit("}")
    flush()
    return result


def helper_graph(code):
    """Find map helpers that may suspend, including callers without a direct Wait."""
    helpers = {}
    blocked = set()
    pattern = r"^(\w+)[ \t]+((?!lib\w+_|UMS|gt_|InitMap\b)\w+)\s*\(([^;{}\n]*)\)\s*\{"
    masked = clean(code)
    for match in re.finditer(pattern, masked, re.MULTILINE):
        kind, name, signature = match.groups()
        depth = 1
        for brace in re.compile(r"[{}]").finditer(masked, match.end()):
            depth += 1 if brace[0] == "{" else -1
            if depth == 0:
                break
        if depth:
            continue
        body = code[match.end() : brace.start()]
        if name in helpers:
            raise ValueError("Ambiguous helper " + name)
        helpers[name] = (kind, signature, body)
        if re.search(r"\b(?:Wait|WaitFor\w+)\s*\(", clean(body)):
            blocked.add(name)
    edges = {n: set(re.findall(r"\b(\w+)\s*\(", clean(v[2]))) for n, v in helpers.items()}
    while True:
        more = {n for n, targets in edges.items() if targets & blocked} - blocked
        if not more:
            break
        blocked.update(more)
    return {n: helpers[n] for n in helpers if n in blocked}


# Generator budgets, not Galaxy depth limits. Stop runaway fan-out on a single trigger.
MAX_EXPANDED_BYTES = 128 * 1024
MAX_WORKER_BYTES = 256 * 1024


def flatten_calls(body, helpers):
    """Expand a finite call path iteratively, using a distinct frame per call site."""
    declarations = []
    sites = []
    active = set()
    output = []
    cost = 0

    def charge(line):
        nonlocal cost
        cost += len(line.encode("utf8")) + 1
        if cost > MAX_EXPANDED_BYTES:
            raise ValueError(f"expanded body exceeds {MAX_EXPANDED_BYTES} bytes")

    def emit(line):
        charge(line)
        output.append(line)

    def lines(text):
        return iter(zip(text.splitlines(), clean(text).splitlines()))

    def specialize(name, args, destination):
        """Evaluate input arguments once and rename locals without touching strings."""
        kind, signature, inner = helpers[name]
        params = arguments(signature)
        if len(params) != len(args) or (kind != "void" and kind not in TYPES):
            raise ValueError("unsupported helper signature")
        if (kind == "void") != (destination is None):
            raise ValueError("expected a direct call or a simple result assignment")
        aliases = {}

        def declare(spec):
            match = re.fullmatch(r"(\w+)\s+(\w+)", spec)
            if not match or match[1] not in TYPES.keys() | {"playergroup"}:
                raise ValueError("unsupported nested local or reference")
            key = "uwFrame" + str(len(sites)) + "v" + str(len(aliases))
            aliases[match[2]] = key
            declaration = match[1] + " " + key + ";"
            charge(declaration)
            declarations.append(declaration)
            return key

        for param, arg in zip(params, args):
            emit(declare(param) + " = " + arg + ";")
        statements = []
        defaults = {
            "bool": "false",
            "int": "0",
            "byte": "0",
            "fixed": "0.0",
            "string": '""',
            "point": "null",
            "playergroup": "null",
            "unit": "null",
            "unitgroup": "null",
        }
        for raw, masked in lines(inner):
            masked = masked.strip()
            if not masked:
                continue
            if (
                not statements
                and re.fullmatch(r"\w+\s+\w+;", masked)
                and not masked.startswith("return")
            ):
                typ = masked.split()[0]
                if typ not in defaults:
                    raise ValueError("nested local needs an explicit default")
                emit(declare(masked[:-1]) + " = " + defaults[typ] + ";")
                continue
            statements.append(raw)
        text = "\n".join(statements)
        for m in reversed(list(re.finditer(r"(?<!\.)\b\w+\b", clean(text)))):
            if m[0] in aliases:
                text = text[: m.start()] + aliases[m[0]] + text[m.end() :]
        # Rewrite an early result into a branch. Its alternative owns the remaining frame.
        # This preserves short-circuit evaluation and avoids a synthetic loop around break.

        if destination:
            final = re.search(r"(?m)^[ \t]*return[ \t]+[^\n;]+;[ \t]*\Z", text)
            if not final:
                raise ValueError("missing final helper result")
            text = text[: final.start()] + destination + " = " + final[0].strip()[6:].lstrip()
        else:
            text = re.sub(r"(?m)^[ \t]*return;[ \t]*\Z", "", text)
        if destination:
            early = r"(?m)^([ \t]*)if\s*(\([^\n]+\))\s*\{\s*return\s+([^;]+);\s*\}[ \t]*$"
            closing = []
            for match in reversed(list(re.finditer(early, clean(text)))):
                prefix = clean(text[: match.start()])
                if prefix.count("{") != prefix.count("}"):
                    continue
                cond = text[match.start(2) : match.end(2)]
                result = text[match.start(3) : match.end(3)]
                text = (
                    text[: match.start()]
                    + f"if {cond} {{\n    {destination} = {result};\n}}\nelse {{"
                    + text[match.end() :]
                )
                closing.append("}")
            if closing:
                text += "\n" + "\n".join(closing)
        if re.search(
            r"\b(?:return|TriggerExecuteWait|WaitFor\w+)\b|^\s*\w+(?:\[\d+\])?\s+\w+\s*[;=]",
            clean(text),
            re.MULTILINE,
        ):
            raise ValueError("early return or unsupported helper body")
        return text

    pre, marker, actions = body.partition("// Actions")
    if not marker:
        raise ValueError("custom action section")
    frames = [(None, lines(actions))]
    while frames:
        parent, source = frames[-1]
        item = next(source, None)
        if item is None:
            frames.pop()
            if parent:
                active.remove(parent)
            continue
        line, token = item
        calls = set(re.findall(r"\b(\w+)\s*\(", token)) & helpers.keys()
        if not calls:
            emit(line)
            continue
        match = re.fullmatch(r"\s*(?:(\w+)\s*=\s*)?(\w+)\s*\((.*)\);\s*", token)
        if not match or match[2] not in helpers or len(calls) != 1:
            raise ValueError("suspending expression")
        destination, name = match[1], match[2]
        if name in active:
            raise ValueError("recursive call to " + name)
        args = arguments(line[match.start(3) : match.end(3)])
        if any(set(re.findall(r"\b(\w+)\s*\(", clean(arg))) & helpers.keys() for arg in args):
            raise ValueError("suspending argument")
        # Account for each invocation, even if a caller has no local variables.
        charge(line)
        active.add(name)
        sites.append((name, len(frames)))
        frames.append((name, lines(specialize(name, args, destination))))
    return "\n".join(declarations) + "\n" + pre + marker + "\n".join(output), sites


def timer_context(actions, code):
    """Save matches for a timer array as bits, never the transient event handle."""
    match = re.search(r"\bEventTimer\(\)\s*==\s*(gv_\w+)\[(\w+)\]((?:\.lv_\w+)*)", clean(actions))
    if not match:
        return actions, []
    path = match[1] + "[i0]" + match[3]
    size = next(
        (
            int(d[0][1])
            for v, t, d in fields(clean(code))
            if v == path and t == "timer" and len(d) == 1
        ),
        0,
    )
    if not 1 <= size <= 30:
        return actions, []
    init = ["uwTimerMask=0;"]
    for i in range(size):
        expr = path.replace("[i0]", f"[{i}]")
        init.append(f"if (EventTimer()=={expr}) {{ uwTimerMask=uwTimerMask | (1<<{i}); }}")
    return actions[: match.start()] + f"((uwTimerMask & (1<<{match[2]}))!=0)" + actions[
        match.end() :
    ], init


def wait_worker(name, body, owner, code="", film=False):
    """Build a trigger worker without reevaluating original GUI conditions."""
    if "// Actions" not in body:
        raise ValueError("blocking call or custom prologue")
    pre, actions = body.split("// Actions", 1)
    guard = re.match(r"\s*if\s*\(!runActions\)\s*\{\s*return true;\s*\}", actions)
    if not guard:
        raise ValueError("custom action guard")
    actions = actions[guard.end() :]
    timer_init = []
    if "EventTimer(" in actions:
        actions, timer_init = timer_context(actions, code)
    if film:
        actions = instrument(actions)
        actions = re.sub(
            r"(?m)^([ \t]*)WaitForCutsceneToEnd\((CutsceneLastCreated\(\)|" + PATH + r")\);",
            r"\1UMSW_EndFilm(\2);",
            actions,
        )
        for last in reversed(list(re.finditer(r"\bCutsceneLastCreated\(\)", clean(actions)))):
            actions = actions[: last.start()] + "UMS_FilmLast()" + actions[last.end() :]
    if re.search(r"\b(?:testConds|runActions|EventTimer|WaitFor\w+)\b", clean(actions)):
        raise ValueError("unsupported event or blocking action")
    if "// Variable Initialization" in pre:
        declarations, initial = pre.split("// Variable Initialization", 1)
        initial = initial.split("// Conditions")[0].strip()
    else:
        declarations, initial = pre.split("// Conditions")[0], ""
    if "(" in initial:
        # A dead initializer already ran in the GUI prologue. Never call it twice.
        lhs = re.fullmatch(r"(lv_\w+)\s*=\s*[^;\n]+;", initial)
        first = re.search(r"\b" + lhs[1] + r"\b", clean(actions)) if lhs else None
        if not lhs or (first and not re.match(r"\s*=(?!=)", actions[first.end() :])):
            raise ValueError("dynamic local initializer")
        initial = ""
    events = []
    for event, kind in [
        ("EventPlayer", "int"),
        ("EventDialogControl", "int"),
        ("EventUnit", "unit"),
    ]:
        if event + "()" in clean(actions):
            var = "uw" + event
            for match in reversed(list(re.finditer(r"\b" + event + r"\(\)", clean(actions)))):
                actions = actions[: match.start()] + var + actions[match.end() :]
            events.append((kind, var, event + "()"))
    if re.search(r"\bEvent\w+\(", clean(actions)):
        raise ValueError("unsupported event context")
    tree, count = wait_tree(actions)
    locals_, data = wait_locals(declarations, initial + "\n" + actions)
    if timer_init:
        locals_.append("int uwTimerMask;")
        data.append(("int", "uwTimerMask"))
    for kind, var, expr in events:
        locals_.append(kind + " " + var + ";")
        data.append((kind, var))
    counts = {}
    fields = []
    for kind, var in data:
        if var == "uwEventPlayer":
            kind = "player"
        if var == "uwEventDialogControl" or (
            kind == "int"
            and re.search(
                r"\b" + re.escape(var) + r"\s*=\s*uwEventDialogControl\s*;", clean(actions)
            )
        ):
            kind = "control"
        counts[kind] = counts.get(kind, 0) + 1
        fields.append((var, "uwData" + kind + str(counts[kind])))
    lines = [
        f"// Resume {name} without replaying prior actions.",
        f"bool UMSW_Run{owner}() {{",
        "    int uwSlot;",
        "    int uwPc;",
        "    fixed uwDelay;",
    ]

    def movie_steps(nodes):
        for item in nodes:
            if isinstance(item, str):
                continue
            head, child = item
            if isinstance(head, int):
                if isinstance(child, tuple) and child[0] == "film":
                    yield head
            else:
                yield from movie_steps(child)

    movies = list(movie_steps(tree))
    if movies:
        lines += ["    int uwGeneration;"]
    if re.search(r"TriggerExecute\([^\n]+,\s*true\);", clean(actions)):
        lines += ["    int uwEntry=uwEpoch;"]
    lines += ["    " + line for line in locals_]
    lines += ["    if (UMS_IsLoading() || UMSX_Held()) { return true; }"]
    lines += [
        f"    uwSlot=UMSW_Claim({owner});",
        "    if (uwSlot>0) {",
        "        uwPc=uwStep[uwSlot];",
        "        uwDelay=uwDeadline[uwSlot];",
        "        uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay;",
    ]
    lines += [f"        {v}={a}[uwSlot];" for v, a in fields]
    if movies:
        condition = " || ".join("uwPc==" + str(step) for step in movies)
        lines += [
            "        if (" + condition + ") {",
            "            uwGeneration=uwEpoch;",
            "            if (UMS_FilmHandle(uwFilm[uwSlot])==c_cutsceneNone) { uwOwner[uwSlot]=0; uwOverflow+=1; return true; }",
            "            WaitForCutsceneToEnd(UMS_FilmHandle(uwFilm[uwSlot]));",
            "            if (!UMSW_EndBlock(uwSlot,uwGeneration)) { return true; }",
            "        }",
            "        else if (!UMSW_Sleep(uwSlot,uwDelay)) { return true; }",
        ]
    else:
        lines += ["        if (!UMSW_Sleep(uwSlot,uwDelay)) { return true; }"]
    lines += ["    }", "    else {", "        uwPc=0;"]
    lines += ["        " + line for line in initial.splitlines() + timer_init]
    lines += [f"        {v}={expr};" for _, v, expr in events]
    lines += ["    }"] + render_waits(tree, owner, name, fields) + ["    return true;", "}"]
    return "\n".join(lines), count, counts


CONTROL_INDEX = galaxy("ControlIndex")


def frame_io(workers, skipped):
    """Emit storage sized by the largest set of live variables, not the whole map."""
    widths = {}
    by_kind = {}
    for owner, (name, worker, count, counts) in workers.items():
        for kind, n in counts.items():
            widths[kind] = max(n, widths.get(kind, 0))
            by_kind.setdefault(kind, []).append((owner, n))
    digest = hashlib.sha256(repr(workers).encode()).hexdigest()[:16]
    lines = [WAIT_RUNTIME, "trigger[513] uwMap;", "int[513] uwLimit;"]
    if "control" in widths:
        lines.append(CONTROL_INDEX)
    for kind, n in widths.items():
        for j in range(1, n + 1):
            lines.append(
                f"{'int' if kind in ('player', 'control') else kind}[129] uwData{kind}{j};"
            )
    lines += [
        "// Copy the live typed fields for one invocation.",
        "void UMSW_Fields(int i,string key,bool save) {",
        "    string k;",
        "    int p;",
        "    int mask;",
    ]
    for kind, n in widths.items():
        for j in range(1, n + 1):
            v = f"uwData{kind}{j}[i]"
            cond = " || ".join("uwOwner[i]==" + str(o) for o, m in by_kind[kind] if m >= j)
            lines += [f"    if ({cond}) {{", f'        k=key+"{kind}{j}";']
            if kind == "playergroup":
                save = f"mask=0; p=0; while (p<c_maxPlayers) {{ if ({v}!=null && PlayerGroupHasPlayer({v},p)) {{ mask=mask | (1<<p); }} p+=1; }} UMS_SaveInt(k,mask);"
                load = f"mask=UMS_LoadInt(k); {v}=PlayerGroupEmpty(); p=0; while (p<c_maxPlayers) {{ if ((mask & (1<<p))!=0) {{ PlayerGroupAdd({v},UMS_GetMappedPlayer(p)); }} p+=1; }}"
            elif kind in ("point", "unitgroup"):
                typ = TYPES[kind]
                save = f"UMS_SaveBool(k,{v}!=null); if ({v}!=null) {{ UMS_Save{typ}(k,{v}); }}"
                load = f"if (UMS_LoadBool(k)) {{ {v}=UMS_Load{typ}(k); }} else {{ {v}=null; }}"
            elif kind == "control":
                save = f"UMS_SaveString(k,UMSW_Key({v}));"
                load = f"{v}=UMSW_Button(UMS_LoadString(k)); if ({v}<0) {{ uwOwner[i]=0; }}"
            elif kind == "player":
                save = f"UMS_SaveInt(k,{v});"
                load = f"{v}=UMS_GetMappedPlayer(UMS_LoadInt(k));"
            else:
                typ = TYPES[kind]
                save = f"UMS_Save{typ}(k,{v});"
                load = f"{v}=UMS_Load{typ}(k);"
            lines += [
                "        if (save) { " + save + " }",
                "        else { " + load + " }",
                "    }",
            ]
    lines.append("}")
    lines.append(galaxy("WaitIO").replace("@schema", digest))
    for owner, (name, worker, count, counts) in workers.items():
        init = "" if name == f"uwMap[{owner}]" else f"uwMap[{owner}]={name}; "
        lines.append(f"    {init}uwLimit[{owner}]={count};")
    lines += ["}", *(value[1] for value in workers.values())]
    report = (
        'DataTableSetString(true,"UMS.WaitReport","Expanded waits    "+IntToString(uwStarted)+" / "+IntToString(uwRestored)+"     Skipped sites    '
        + str(skipped)
        + '     Issues    "+IntToString(uwOverflow));'
    )
    if any("uwFilm[uwSlot]" in entry[1] for entry in workers.values()):
        lines.insert(0, "int[129] uwFilm;")
        lines = [
            line.replace(
                "    uwStep[i]=step;\n    uwDeadline[i]=GameGetMissionTime()",
                "    uwStep[i]=step;\n    uwFilm[i]=0;\n    uwDeadline[i]=GameGetMissionTime()",
            )
            .replace(
                "            UMSW_Fields(i,k,true);",
                '            if (uwFilm[i]>0) { UMS_SaveInt(k+"film",uwFilm[i]); }\n            UMSW_Fields(i,k,true);',
            )
            .replace(
                "                UMSW_Fields(i,k,false);",
                '                uwFilm[i]=UMS_LoadInt(k+"film");\n                UMSW_Fields(i,k,false);',
            )
            for line in lines
        ]
    if any("uwReal[uwSlot]" in entry[1] for entry in workers.values()):
        lines.insert(0, "timer uwClock;\nbool[129] uwReal;")
        lines = [
            line.replace("    uwSerial[i]+=1;", "    uwReal[i]=false;\n    uwSerial[i]+=1;")
            .replace(
                "        Wait(remaining,c_timeGame);",
                "        if (uwReal[i]) { Wait(remaining,c_timeReal); }\n        else { Wait(remaining,c_timeGame); }",
            )
            .replace(
                "remaining=uwDeadline[i]-GameGetMissionTime();",
                "if (uwReal[i]) { remaining=uwDeadline[i]-TimerGetElapsed(uwClock); }\n        else { remaining=uwDeadline[i]-GameGetMissionTime(); }",
            )
            .replace("uwPauseSerial+=1;", "uwPauseSerial+=1; TimerPause(uwClock,true);")
            .replace(
                "void UMSW_Install() {",
                'bool UMSW_Thaw(bool testConds,bool runActions) { if (runActions) { TimerPause(uwClock,false); } return true; }\nvoid UMSW_Install() {\n    UMSX_Bind(22,TriggerCreate("UMSW_Thaw"));',
            )
            .replace(
                "if (!uwPending[i]) { left-=GameGetMissionTime(); }",
                'UMS_SaveBool(k+"rt",uwReal[i]);\n            if (!uwPending[i]) { if (uwReal[i]) { left-=TimerGetElapsed(uwClock); } else { left-=GameGetMissionTime(); } }',
            )
            .replace(
                "uwDeadline[i]=UMS_LoadReal",
                'uwReal[i]=UMS_LoadBool(k+"rt");\n                uwDeadline[i]=UMS_LoadReal',
            )
            .replace(
                "uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay;",
                "if (uwReal[uwSlot]) { uwDeadline[uwSlot]=TimerGetElapsed(uwClock)+uwDelay; }\n        else { uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay; }",
            )
            .replace(
                "void UMSW_Install() {",
                "void UMSW_Install() {\n    uwClock=TimerCreate();\n    TimerStart(uwClock,500000.0,false,c_timeReal);",
            )
            for line in lines
        ]
    return (
        "\n".join(lines)
        .replace("uwStarted+=1;", "uwStarted+=1;\n            " + report)
        .replace(
            "    return true;\n}\n\n// Use the original",
            "    " + report + "\n    return true;\n}\n\n// Use the original",
        )
    )


def guard_waits(root, node, body):
    """Keep the original GUI flow, cancelling a stale invocation at its next direct Wait."""
    steps = []
    calls = {e.get("Id"): e for e in root.findall("Element[@Type='FunctionCall']")}

    def walk(e, depth=0):
        if depth > 64:
            raise ValueError("cyclic GUI calls")
        for ref in e:
            if ref.get("Type") != "FunctionCall" or ref.get("Library"):
                continue
            action = calls.get(ref.get("Id"))
            if action is None or action.find("Disabled") is not None:
                continue
            if action.find("FunctionDef[@Library='Ntve'][@Id='00000242']") is not None:
                steps.append(action)
            else:
                walk(action, depth + 1)

    walk(node)
    matches = list(
        re.finditer(r"(?m)^[ \t]*Wait\(([^;\n]+),\s*(c_timeGame|c_timeReal)\);[ \t]*$", clean(body))
    )
    if not steps or len(matches) != len(steps) or len({id(e) for e in steps}) != len(steps):
        return body, 0
    if any(re.search(r'\bauto\w+|["{}]', body[m.start() : m.end()]) for m in matches):
        return body, 0
    for action, m in reversed(list(zip(steps, matches))):
        statement = f"if (!UMSW_Guard({m[1]}, {m[2]})) {{ return true; }}"
        branch = action.find("SubFunctionType")
        for child in list(action):
            action.remove(child)
        ET.SubElement(action, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
        if branch is not None:
            action.append(branch)
        ET.SubElement(action, "ScriptCode").text = block(statement)
        body = body[: m.start()] + "    " + statement + body[m.end() :]
    return body, len(steps)


GUARD_RUNTIME = galaxy("WaitGuard")


def restart_bind(root, node, body, name, owner):
    """Restart only an identified context-free instance suspended at a direct wait."""
    masked = clean(body)
    if re.search(
        r"\b(?:Event\w+|TriggerGetCurrent|WaitFor\w+|TriggerExecuteWait|lib\w+_gf_LoadUMS)\s*\(",
        masked,
    ):
        return body, 0
    pauses = list(
        re.finditer(r"(?m)^[ \t]*Wait\(([^;\n]+),\s*(c_timeGame|c_timeReal)\);[ \t]*$", masked)
    )
    if not pauses or len(pauses) != len(re.findall(r"\bWait\s*\(", masked)):
        return body, 0
    # Match each authored action to its generated code before touching the XML.
    calls = {e.get("Id"): e for e in root.findall("Element[@Type='FunctionCall']")}
    edits = []
    seen = set()
    for ref in node.findall("Action"):
        action = calls.get(ref.get("Id"))
        if action is None or action.find("Disabled") is not None:
            continue
        if id(action) in seen:
            return body, 0
        seen.add(id(action))
        custom = action.find("ScriptCode")
        if custom is not None:
            for m in re.finditer(r"(?m)^[ \t]*Wait\([^;\n]+\);[ \t]*$", clean(custom.text or "")):
                edits.append((custom, m))
        elif action.find("FunctionDef[@Library='Ntve'][@Id='00000242']") is not None:
            edits.append((action, None))
    if len(edits) != len(pauses):
        return body, 0
    for (element, local), m in zip(edits, pauses):
        if (
            local
            and element.text[local.start() : local.end()].strip()
            != body[m.start() : m.end()].strip()
        ):
            return body, 0
        if not local and re.search(r'\bauto\w+|["{}]', body[m.start() : m.end()]):
            return body, 0
    for (element, local), m in reversed(list(zip(edits, pauses))):
        duration = body[m.start(1) : m.end(1)]
        line = f"if (!UMSW_RestartWait({owner},{duration},{m[2]})) {{ return true; }}"
        if local:
            element.text = (
                element.text[: local.start()] + "            " + line + element.text[local.end() :]
            )
        else:
            for child in list(element):
                element.remove(child)
            ET.SubElement(element, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
            ET.SubElement(element, "ScriptCode").text = block(line)
        body = body[: m.start()] + "    " + line + body[m.end() :]
    return body, len(pauses)


def restart_hooks(runtime, owners):
    """Serialize active counts for known owners and drain each restored count exactly once."""
    if not owners:
        return runtime
    support = galaxy("Restart")
    runtime = runtime.replace(
        "// Store the remaining game time", support + "\n// Store the remaining game time"
    )
    save = []
    load = ["    urTotal=0;"]
    launch = []
    for owner, name in owners:
        save.append(f"    UMSW_RecordRestart({owner},{name});")
        load.append(f'    urSleeping[{owner}]=0; urPending[{owner}]=UMS_LoadInt("UR{owner}");')
        launch.append(f"    UMSW_Drain({owner},{name});")
    launch.append(
        '    DataTableSetString(true,"UMS.Restarts","Restarted  "+IntToString(urTotal)+"    Repeated rewards possible");'
    )
    for fn, parts in [("Save", save), ("Load", load), ("Launch", launch)]:
        start = runtime.index("bool UMSW_" + fn + "(")
        pos = runtime.index("\n}", start)
        at = runtime.rindex("    return true;", start, pos)
        runtime = runtime[:at] + "\n".join(parts) + "\n" + runtime[at:]
    return runtime


def delayed_library_entries(root, code, next_owner):
    """Move a single initial game delay to a map worker. Keep the original GUI tail."""
    mask = clean(code)
    changes = []
    extra = []
    for lib in root.findall("Library"):
        prefix = "lib" + lib.get("Id", "") + "_gt_"
        if lib.find("Root") is None or lib.get("Id") == "A55E0401":
            continue
        names = re.findall(r"^trigger\s+(" + re.escape(prefix) + r"\w+)\s*;", mask, re.MULTILINE)
        nodes = gui_order(lib)
        if len(names) != len(nodes):
            continue
        calls = {e.get("Id"): e for e in lib.findall("Element[@Type='FunctionCall']")}
        moved = False
        for name, node in zip(names, nodes):
            event = node.find("Event")
            action = node.find("Action")
            if (
                event is None
                or action is None
                or len(node.findall("Event")) != 1
                or node.find("Condition") is not None
            ):
                continue
            if len(node.findall("Action")) < 2 or node.find("InitiallyOff") is not None:
                continue
            if any(
                ref.get("Id") not in calls
                or calls[ref.get("Id")].find(f"FunctionDef[@Library='Ntve'][@Id='{fid}']") is None
                for ref, fid in [(event, "00000120"), (action, "00000242")]
            ):
                continue
            # Declaration, creation and MapInit must be the only references to this handler.
            if len(re.findall(r"\b" + name + r"\b", mask)) != 3:
                continue
            body = re.search(
                r"^bool " + name + r"_Func\s*\(bool testConds,\s*bool runActions\)\s*\{(.*?)^\}",
                mask,
                re.MULTILINE | re.DOTALL,
            )
            start = re.search(r"(?m)^[ \t]*TriggerAddEventMapInit\(" + name + r"\);", mask)
            if not body or not start or len(re.findall(r"\bWait\s*\(", body[1])) != 1:
                continue
            gate = re.search(
                r"if\s*\(!runActions\)\s*\{\s*return true;\s*\}\s*(Wait\((\d+(?:\.\d+)?),\s*c_timeGame\);)",
                body[1],
            )
            if not gate or re.search(r"\bEvent\w+\(", body[1]):
                continue
            owner = next_owner + len(extra)
            if owner > 512:
                break
            # The saved timer is map-owned. The library never calls a later map definition.
            text = (
                "// Actions\n    if (!runActions) { return true; }\n    "
                + gate[1]
                + "\n    if (TriggerIsEnabled("
                + name
                + ")) {\n        TriggerExecute("
                + name
                + ",false,true);\n    }\n    return true;"
            )
            worker, num, counts = wait_worker(f"uwMap[{owner}]", text, owner)
            changes.extend(
                [
                    (start.start(), start.end()),
                    (body.start(1) + gate.start(1), body.start(1) + gate.end(1)),
                ]
            )
            node.remove(event)
            node.remove(action)
            moved = True
            extra.append((owner, name, worker, num, counts))
        if moved:
            prune_actions(lib)
    for a, b in sorted(changes, reverse=True):
        code = code[:a] + code[b:]
    return code, extra


def helper_entries(root, code, helpers, next_owner):
    """Give an otherwise uncalled GUI action a real continuation for later direct use."""
    functions = []

    def visit(parent):
        for ref in parent.findall("Item"):
            kind = ref.get("Type")
            if kind not in ("Category", "FunctionDef"):
                continue
            node = root.find(f"Element[@Type='{kind}'][@Id='{ref.get('Id')}']")
            if node is None or node.find("Disabled") is not None:
                continue
            if kind == "Category":
                visit(node)
            elif node.findtext("Identifier") != "UMSMapBanks":
                functions.append(node)

    visit(root.find("Root"))
    mask = clean(code)
    definitions = list(
        re.finditer(r"^(\w+) (gf_\w+)\s*\(([^;\n]*)\)\s*\{(.*?)^\}", mask, re.MULTILINE | re.DOTALL)
    )
    if len(definitions) != len(functions):
        return code, []
    extra = []
    edits = []
    defaults = {
        "int": "0",
        "bool": "false",
        "string": '""',
        "fixed": "0.0",
        "point": "null",
        "unit": "null",
        "unitgroup": "null",
        "playergroup": "null",
        "byte": "0",
    }
    for node, m in zip(functions, definitions):
        kind, name, signature, body = m.groups()
        if name not in helpers or kind != "void" or node.find("FlagAction") is None:
            continue
        # Reachable helpers are handled by inline expansion at each supported caller.
        if len(re.findall(r"\b" + name + r"\s*\(", mask)) != 2 or not re.search(
            r"void\s+" + name + r"\s*\([^;{}]*\);", mask[: m.start()]
        ):
            continue
        if re.search(r"\b(?:Event\w+|TriggerExecute|TriggerGetCurrent|gf_\w+)\s*\(", body):
            continue
        params = re.findall(r"\b(\w+)\s+(lp_\w+)\b", signature)
        if len(params) != len(node.findall("Parameter")) or any(
            t not in defaults for t, _ in params
        ):
            continue
        original = node.findall("FunctionCall")
        waits = sum(
            root.find(
                f"Element[@Type='FunctionCall'][@Id='{ref.get('Id')}']/FunctionDef[@Library='Ntve'][@Id='00000242']"
            )
            is not None
            for ref in original
        )
        if waits == 0 or waits != len(re.findall(r"\bWait\s*\(", body)):
            continue
        owner = next_owner + len(extra)
        if owner > 512:
            break
        argnames = [f"uwArg{i}" for i in range(len(params))]
        declaration = ",".join(t + " " + v for (t, _), v in zip(params, argnames))
        invoke = f"UMSW_Run{owner}(" + ",".join(v for _, v in params) + ");"
        entry = (
            "// Actions\n    if (!runActions) { return true; }\n    "
            + name
            + "("
            + ",".join(argnames)
            + ");\n    return true;"
        )
        try:
            flat, _ = flatten_calls(entry, helpers)
            worker, num, counts = wait_worker("TriggerGetCurrent()", flat, owner)
        except (ValueError, RecursionError):
            continue
        if num != waits or len(worker.encode("utf8")) > MAX_WORKER_BYTES:
            continue
        worker = worker.replace(f"bool UMSW_Run{owner}()", f"bool UMSW_Run{owner}({declaration})")
        # Never schedule the helper on a fresh game. Its entry is for an existing saved frame.
        uid = f"{0xAB225000 + owner:08X}"
        if root.find(f"Element[@Id='{uid}']") is not None:
            raise ValueError("Helper ID collision")
        for ref in original:
            node.remove(ref)
        ET.SubElement(node, "FunctionCall", Type="FunctionCall", Id=uid)
        call = ET.SubElement(root, "Element", Type="FunctionCall", Id=uid)
        ET.SubElement(call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
        ET.SubElement(call, "ScriptCode").text = block(invoke)
        edits.extend(
            [
                (m.start(), m.start(), f"bool UMSW_Run{owner}({declaration});\n"),
                (m.start(4), m.end(4), "\n    " + invoke + "\n"),
            ]
        )
        extra.append((owner, name, worker, num, counts, ",".join(defaults[t] for t, _ in params)))
    for a, b, text in sorted(edits, reverse=True):
        code = code[:a] + text + code[b:]
    return code, extra


def extra_entries(workers, entries, report):
    """Bind synthetic resume handles. Map-init continuations also start once on install."""
    install = []
    callbacks = []
    for owner, name, worker, n, counts, *args in entries:
        fn = f"UMSW_Entry{owner}"
        workers[owner] = (f"uwMap[{owner}]", worker, n, counts)
        install.append(f'    uwMap[{owner}]=TriggerCreate("{fn}");')
        callbacks.append(
            f"// Resume {name} through its saved worker.\nbool {fn}(bool testConds,bool runActions) {{\n    if (!runActions) {{ return true; }}\n    return UMSW_Run{owner}({args[0] if args else ''});\n}}"
        )
        if not args:
            install.append(f"    TriggerExecute(uwMap[{owner}],false,false);")
        report.append(("HelperWait" if args else "LibraryInitWait") + f"\t{n}\t{name}")
    return install, callbacks


def expand_waits(root, code, cinema=False, local_code=""):
    """Replace supported trigger actions only in the generated components copy."""
    pin_fields(root, code)
    order = gui_order(root)
    names = re.findall(r"^trigger\s+(gt_\w+)\s*;", clean(code), re.MULTILINE)
    if len(names) != len(order) or len(names) != len(set(names)):
        raise ValueError(
            "GUI order differs from generated trigger declarations. Re-export a clean map."
        )
    if len(names) > 512:
        raise ValueError("Expanded supports 512 map triggers.")
    nodes = dict(zip(names, order))
    helpers = helper_graph(code + "\n" + local_code)
    code, library = delayed_library_entries(root, code, len(names) + 1)
    code, standalone = helper_entries(root, code, helpers, len(names) + len(library) + 1)
    workers = {}
    specialized = set()
    guarded = 0
    restartable = []
    skipped = 0
    report = []
    pattern = r"^bool (gt_\w+)_Func\s*\(bool testConds,\s*bool runActions\)\s*\{(.*?)^\}"
    matches = list(re.finditer(pattern, code, re.MULTILINE | re.DOTALL))
    if [m[1] for m in matches] != names:
        raise ValueError("Expected editor-generated trigger functions in declaration order.")
    patches = []
    present = {e.get("Id") for e in root.findall("Element")}
    for owner, m in enumerate(matches, 1):
        name, body = m.groups()
        count = len(re.findall(r"\bWait\s*\(", clean(body)))
        nested = set(re.findall(r"\b(\w+)\s*\(", clean(body))) & helpers.keys()
        cinema_count = (
            len(
                re.findall(
                    r"\b(?:UMS_FilmCampaign\(|WaitForCutsceneToEnd\((?:CutsceneLastCreated\(\)|gv_\w+[^;\n]*)\))",
                    clean(body),
                )
            )
            if cinema
            else 0
        )
        if not count and not nested and not cinema_count:
            continue
        node = nodes[name]
        try:
            if "libA55E0401_gf_LoadUMS(" in body:
                raise ValueError("initialization trigger")
            expanded, chain = flatten_calls(body, helpers) if nested else (body, [])
            count = len(re.findall(r"\bWait\s*\(", clean(expanded)))
            worker, num, counts = wait_worker(name, expanded, owner, code, cinema)
            if num != count + cinema_count:
                raise ValueError("unmatched waits")
            if chain and len(worker.encode("utf8")) > MAX_WORKER_BYTES:
                raise ValueError(f"worker exceeds {MAX_WORKER_BYTES} bytes")
            for target, depth in chain:
                specialized.add(target)
                report.append(f"InlinedCall\t{depth}\t{name} -> {target}")
        except (ValueError, RecursionError) as exc:
            skipped += count + cinema_count
            if count and not nested and not cinema_count and "LoadUMS(" not in body:
                patched, n = restart_bind(root, node, body, name, owner)
                if n:
                    restartable.append((owner, name))
                    patches.append((m.start(2), m.end(2), patched))
                    report.append(
                        f"Restarted\t{n}\t{name} (active only, repeated actions possible)"
                    )
                    continue
            guarded_body, n = guard_waits(root, node, body) if "LoadUMS(" not in body else (body, 0)
            if n:
                patches.append((m.start(2), m.end(2), guarded_body))
                guarded += n
                report.append(f"GuardedWait\t{n}\t{name} (cancel only)")
            if count + cinema_count > n or nested:
                report.append(f"NativeWait\t{count + cinema_count - n}\t{name} ({exc})")
            continue
        uid = f"{0xAB180000 + owner:08X}"
        if uid in present:
            raise ValueError("Wait action ID collision.")
        for act in node.findall("Action"):
            node.remove(act)
        ET.SubElement(node, "Action", Type="FunctionCall", Id=uid)
        call = ET.SubElement(root, "Element", Type="FunctionCall", Id=uid)
        ET.SubElement(call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
        ET.SubElement(call, "ScriptCode").text = block(f"UMSW_Run{owner}();")
        pos = m.start(2) + body.index("// Actions")
        patches.append(
            (
                pos,
                m.end(2),
                f"// Actions\n    if (!runActions) {{ return true; }}\n    UMSW_Run{owner}();\n    return true;\n",
            )
        )
        workers[owner] = (name, worker, num, counts)
        if cinema_count:
            report.append(f"FilmContinuation\t{cinema_count}\t{name}")
        if count:
            report.append(f"ResumableWait\t{count}\t{name}")
    # A retained helper definition is not a second native wait when all callers
    # were converted. Follow the remaining entry points through the helper graph.
    native = set()
    if specialized:
        remaining = clean(code)
        for start, end, _ in reversed(patches):
            remaining = remaining[:start] + remaining[end:]
        definitions = r"^\w+[ \t]+gf_\w+\s*\([^;\n]*\)\s*(?:;|\{.*?^\})"
        remaining = re.sub(definitions, "", remaining, flags=re.MULTILINE | re.DOTALL)
        native = set(re.findall(r"\b(\w+)\s*\(", remaining)) & helpers.keys()
        pending = list(native)
        while pending:
            targets = set(re.findall(r"\b(\w+)\s*\(", clean(helpers[pending.pop()][2])))
            extra = (targets & helpers.keys()) - native
            pending.extend(extra)
            native.update(extra)
    for m in re.finditer(
        r"^\w+ (gf_\w+)\s*\([^\n]*\)\s*\{(.*?)^\}", code, re.MULTILINE | re.DOTALL
    ):
        n = len(re.findall(r"\bWait\s*\(", clean(m[2])))
        if m[1] in specialized and m[1] not in native:
            continue
        if (
            n
            and len(re.findall(r"\b" + m[1] + r"\s*\(", clean(code))) <= 2
            and re.search(r"\b" + m[1] + r"\s*\([^;{}]*\);", clean(code[: m.start()]))
        ):
            report.append(f"UnusedHelper\t{n}\t{m[1]} (no direct calls)")
        elif n:
            report.append(f"NativeWait\t{n}\t{m[1]} (function call stack)")
            skipped += n
    for start, end, patch in reversed(patches):
        code = code[:start] + patch + code[end:]
    for lib in re.finditer(
        r"^bool (lib\w+_gt_\w+)_Func\s*\([^;\n]*\)\s*\{(.*?)^\}", code, re.MULTILINE | re.DOTALL
    ):
        n = len(re.findall(r"\bWait\s*\(", clean(lib[2])))
        if n:
            skipped += n
            report.append(f"LibraryWait\t{n}\t{lib[1]} (outside map triggers)")
    install, callbacks = extra_entries(workers, library + standalone, report)
    if not workers and not guarded and not restartable:
        return code, "", "\n".join(report) + "\n"
    runtime = restart_hooks(frame_io(workers, skipped), restartable) + (
        GUARD_RUNTIME if guarded else ""
    )
    if install:
        runtime = runtime.replace(
            "void UMSW_Install() {", "void UMSW_Install() {\n" + "\n".join(install)
        )
        runtime += "\n" + "\n".join(callbacks)
    return code, runtime, "\n".join(report) + "\n"


def prune_actions(root):
    """Remove detached action trees that make SC2 mark a clean copy dirty on open."""
    ephemeral = {"FunctionCall", "Param", "Comment"}
    nodes = {(e.get("Type"), e.get("Id")): e for e in root.findall("Element")}
    pending = [root.find("Root")] + [n for (kind, _), n in nodes.items() if kind not in ephemeral]
    used = set()
    while pending:
        parent = pending.pop()
        for ref in parent.iter():
            if ref is parent or (ref.get("Library") and ref.get("Library") != root.get("Id")):
                continue
            key = (ref.get("Type"), ref.get("Id"))
            if key[0] in ephemeral and key in nodes and key not in used:
                used.add(key)
                pending.append(nodes[key])
    stale = [e for key, e in nodes.items() if key[0] in ephemeral and key not in used]
    if stale:
        removed = set(stale)
        root[:] = [e for e in root if e not in removed]
    return len(stale)
