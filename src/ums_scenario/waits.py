"""Compile resumable call frames and wait continuations."""

import math
import re
import xml.etree.ElementTree as ET
from itertools import product

from .analysis.call_graph import TRANSMISSIONS, custom_entries, functions, suspending, wait_calls
from .analysis.dependencies import library_helpers
from .analysis.liveness import empty_handle, live_after_wait
from .analysis.records import pin_fields

# The native trigger still owns its wait. Only parked invocations need a frame.
# Slot zero means an ordinary entry. A generation invalidates obsolete sleepers.
from .compiler.custom import (
    action_locals,
    bind_local_entries,
    editable_callbacks,
    sync_callbacks,
)
from .compiler.dynamic import instrument_dynamic
from .compiler.entry import entry_bridge, entry_values, event_values, is_player_response
from .compiler.custom import install_lazy
from .compiler.exits import exit_scope
from .compiler.expressions import first_result
from .compiler.frames import MAX_OWNERS, frame_io
from .compiler.visual_waits import lower_blocking_fades, pin_scroll_controls
from .compiler.sound import LITERAL_LINK, sound_waits
from .films import instrument
from .parser.statements import canonical, parse
from .source import PATH, TYPES, arguments, block, clean, fields, gui_order, trigger_nodes
from .templates import galaxy

def wait_tree(body, sleep_lines=None):
    """Assign continuation positions to structured statements in emission order."""
    stack = [[]]
    count = 0
    for line_no, (raw, masked) in enumerate(zip(body.splitlines(), clean(body).splitlines()), 1):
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
            label = line[:-1].strip()
            if label.startswith("for "):
                prefix = label.index("(") + 1
                end = label.index(";")
                init = label[prefix:end].strip()
                if init:
                    if not re.fullmatch(r"\w+\s*=.+", init):
                        raise ValueError("unsupported loop initializer")
                    stack[-1].append(init + ";")
                    label = label[:prefix] + label[end:]
            stack[-1].append((label, children))
            stack.append(children)
        elif re.fullmatch(r"(?:UMS_FilmCampaign\(.*\)|UMSW_EndFilm\(.*\));", token):
            count += 1
            stack[-1].append((count, ("film", line)))
        elif re.fullmatch(r"TriggerExecute\s*\(.*\);", token) and any(wait_calls(line)):
            count += 1
            stack[-1].append(
                (count, ("join", line[line.index("(") + 1 : line.rindex(")")]))
            )
        elif re.fullmatch(r"TransmissionSendForPlayer(?:Select)?\(.*\);", token) and any(wait_calls(line)):
            func, args = line.split("(", 1)
            parts = arguments(args[:-2])
            if len(parts) != TRANSMISSIONS[func]:
                raise ValueError("unexpected transmission signature")
            # Keep argument evaluation order and the actual native wait. Only the
            # restored branch sleeps for an estimate instead of resending dialogue.
            parts[8] = "UMSW_LineTime(uwSlot," + parts[8] + ")"
            count += 1
            stack[-1].append((count, ("dialogue", func + "(" + ",".join(parts) + ");")))
        elif re.fullmatch(r"UMSW_Audio\(.*\);", token):
            count += 1
            stack[-1].append((count, ("audio", arguments(line[11:-2]))))
        elif re.fullmatch(
            r"(?:SoundLengthQueryWait\(\)|PortraitWaitForLoad\((?:lib\w+_)?gv_\w+\)|TriggerWaitForTrigger\((?:lib\w+_)?(?:gt|gv)_\w+,\s*(?:true|false)\));",
            token,
        ):
            count += 1
            replay = line
            if (
                line == "SoundLengthQueryWait();"
                and stack[-1]
                and isinstance(stack[-1][-1], str)
                and re.fullmatch(rf"SoundLengthQuery\((?:\w+(?:\[\w+\])?|{LITERAL_LINK})\);", stack[-1][-1])
            ):
                replay = stack[-1][-1] + " " + line
            stack[-1].append((count, ("barrier", line, replay)))
        elif re.fullmatch(r"Wait\s*\(.*,\s*c_time(?:Game|Real|AI)\s*\);", token):
            count += 1
            if sleep_lines is not None:
                sleep_lines[count] = line_no
            delay = line[line.index("(") + 1 : line.rindex(",")]
            stack[-1].append(
                (
                    count,
                    ("real", delay)
                    if re.search(r",\s*c_timeReal\s*\);$", token)
                    else ("ai", delay)
                    if re.search(r",\s*c_timeAI\s*\);$", token)
                    else delay,
                )
            )
        elif re.fullmatch(r"if .*\{ (break|continue|return (?:true|false)); \}", token) and not any(wait_calls(line)):
            stack[-1].append(line)
        elif re.search(r"\bWait\s*\(|[{}]", token) or not token.endswith(";"):
            raise ValueError("non-game wait or multiline statement " + token[:65])
        else:
            stack[-1].append(line)
    if len(stack) != 1 or not count:
        raise ValueError("incomplete trigger")
    return stack[0], count

def rebound_movies(nodes):
    """Rebind a library-owned player variable before waiting on its new handle."""
    for node in nodes:
        if isinstance(node, str):
            continue
        head, body = node
        if not isinstance(head, int):
            yield from rebound_movies(body)
        elif isinstance(body, tuple) and body[0] == "film":
            match = re.fullmatch(r"UMSW_EndFilm\((lib\w+_gv_\w+)\);", body[1])
            if match:
                yield head, match[1]

def special_sites(nodes, kinds):
    """Enumerate the assigned program counters for selected blocking operations."""
    for item in nodes:
        if isinstance(item, str):
            continue
        head, child = item
        if isinstance(head, int):
            if isinstance(child, tuple) and child[0] in kinds:
                yield head
        else:
            yield from special_sites(child, kinds)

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
            raise ValueError("unlowered loop initializer")
        test = test.strip() or "true"
        return f"for (; {ranges(children)} || (uwPc==0 && ({test})); {update.strip()})"
    return (
        head[:start] + "(" + ranges(children) + " || (uwPc==0 && (" + condition + ")))"
    )


def array_indices(shape):
    """Expand small fixed arrays in deterministic row-major order."""
    dims = [int(n) for n in re.findall(r"\d+", shape)]
    if not dims or len(dims) > 4 or min(dims) < 1 or math.prod(dims) > 64:
        raise ValueError("unsupported local array size")
    return [
        "".join(f"[{i}]" for i in indices)
        for indices in product(*(range(d) for d in dims))
    ]


def wait_locals(pre, actions, reset=None):
    """Capture only values that can cross a wait, including loop indices."""
    variables = []
    live = None
    constants = []
    repeated = []
    stack = []
    for line in clean(actions).splitlines():
        if line.strip().endswith("{"):
            stack.append([line])
        elif line.strip() == "}":
            part = "\n".join(stack.pop())
            if part.strip().startswith(("for ", "while ")) and re.search(
                r"\b(?:Wait|TriggerExecute|UMS_FilmCampaign|UMSW_EndFilm|TriggerWaitForTrigger|PortraitWaitForLoad|SoundLengthQueryWait|UMSW_Audio|TransmissionSendForPlayer(?:Select)?)\s*\(",
                part,
            ):
                repeated.append(part)
        for group in stack:
            group.append(line)
    active = clean(actions)
    waits = [
        m.start()
        for m in re.finditer(
            r"\b(?:Wait|TriggerExecute|UMS_FilmCampaign|UMSW_EndFilm|TriggerWaitForTrigger|PortraitWaitForLoad|SoundLengthQueryWait|UMSW_Audio|TransmissionSendForPlayer(?:Select)?)\s*\(",
            active,
        )
    ]
    for line in pre.splitlines():
        line = line.strip()
        if not line or line.startswith("//"):
            continue
        if line.startswith("const "):
            constants.append(line)
            continue
        match = re.fullmatch(r"(\w+)((?:\[\d+\])*)\s+(\w+);", line)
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
        if kind not in TYPES or size:
            if live is None:
                live = live_after_wait(actions)
            if name not in live:
                continue
        if reset is not None and kind in ("actor", "transmissionsource") and waits:
            factory = empty_handle(actions, name, kind)
            if factory:
                reset.append(f"{name}={factory};")
                continue
        if kind not in TYPES and kind not in {"playergroup", "trigger", "region"}:
            raise ValueError("live " + kind + " local")
        if size:
            variables.extend((kind, name + index) for index in array_indices(size))
        else:
            variables.append((kind, name))
    return constants, variables


def render_waits(nodes, owner, trigger, fields, indent="    ", live_units=None, loop=False):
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
            barrier = isinstance(body, tuple) and body[0] == "barrier"
            ai = isinstance(body, tuple) and body[0] == "ai"
            if barrier:
                emit(f"if (uwPc=={head}) {{")
                emit("    uwGeneration=uwEpoch;")
                emit("    " + body[2])
                emit("    if (!UMSW_EndBlock(uwSlot,uwGeneration)) { return true; }")
                emit("    uwPc=0;")
                emit("}")
            else:
                emit(f"if (uwPc=={head}) {{ uwPc=0; }}")
            emit("else if (uwPc==0) {")
            real = isinstance(body, tuple) and body[0] == "real"
            join = isinstance(body, tuple) and body[0] == "join"
            film = isinstance(body, tuple) and body[0] == "film"
            if real or ai:
                body = body[1]
            audio = isinstance(body, tuple) and body[0] == "audio"
            if audio:
                start = "-" + body[1][2] if len(body[1]) == 3 else ""
                emit(f"    uwDelay=SoundLengthSync({body[1][0]})-{body[1][1]}{start};")
                emit("    if (uwDelay<0.0) { uwDelay=0.0; }")
            elif isinstance(body, tuple) and body[0] == "dialogue":
                emit("    uwDelay=0.0;")
            elif film or join or barrier:
                emit("    uwDelay=0.0;")
            else:
                emit(f"    uwDelay={body};")
            emit(f"    uwSlot=UMSW_Park({owner},{head},uwDelay,{trigger});")
            emit("    if (uwSlot>0) {")
            if loop:
                emit(f"        uwLoop[uwSlot]=IntLoopCurrent(); // cursor {head}")
            if ai:
                emit(
                    "        uwAI[uwSlot]=true; uwDeadline[uwSlot]=AIGetTime()+uwDelay;"
                )
            if real or audio:
                emit(
                    "        uwReal[uwSlot]=true; uwDeadline[uwSlot]=TimerGetElapsed(uwClock)+uwDelay;"
                )
            for name, array in fields:
                # A local can refer to a dead unit between two assignments.
                # Explicitly clear unused slots on every park, including reuse.
                value = name
                if (live_units and head in live_units and re.fullmatch(r"uwDataunit\d+", array)
                        and name.split("[")[0] not in live_units[head]):
                    value = "null"
                emit(f"        {array}[uwSlot]={value};")
            if film:
                if body[1].startswith("UMSW_EndFilm("):
                    expr = body[1][len("UMSW_EndFilm(") : -2]
                    emit(f"        uwFilm[uwSlot]=UMS_FilmSlot({expr});")
                else:
                    emit("        uwFilm[uwSlot]=16;")
            emit("    }")
            if audio:
                emit("    uwGeneration=uwEpoch;")
                emit(f"    SoundWait(SoundLastPlayed(),{body[1][1]},c_soundOffsetEnd);")
                emit("    if (!UMSW_EndBlock(uwSlot,uwGeneration)) { return true; }")
            elif barrier or (isinstance(body, tuple) and body[0] == "dialogue"):
                emit("    uwGeneration=uwEpoch;")
                emit("    " + body[1])
                emit("    if (!UMSW_EndBlock(uwSlot,uwGeneration)) { return true; }")
            elif join:
                emit(f"    if (!UMSW_Call(uwSlot,{body[1]})) {{ return true; }}")
            elif film:
                emit("    uwGeneration=uwEpoch;")
                if body[1].startswith("UMSW_EndFilm("):
                    emit(
                        f"    if ({expr}!=c_cutsceneNone) {{ WaitForCutsceneToEnd({expr}); }}"
                    )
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
            inside = loop
            if label.startswith("for ") and "IntLoopDone(" in label and list(sites(children)):
                from .compiler.loop_cursor import loop_end
                end = loop_end(nodes[i-2] if i>=2 else None, loop)
                emit(f"    if (uwPc>0) {{ IntLoopBegin(uwLoop[uwSlot],{end}); }} // cursor resume")
                inside = True
            emit("    " + guard_header(label, children) + " {")
            result.extend(
                render_waits(children, owner, trigger, fields, indent + "        ", live_units, inside)
            )
            emit("    }")
        emit("}")
    flush()
    return result


def helper_graph(code, local_code=""):
    """Find map helpers that may suspend, including callers without a direct Wait."""
    candidates = [
        fn
        for fn in functions(code)
        if not re.match(r"(?:libA55E0401_|lib\w+_gt_|UMS|ums_|gt_|InitMap\b)", fn.name)
    ]
    # Local files may use the same prefixes as generated libraries or triggers.
    candidates.extend(functions(local_code))
    blocked = suspending(candidates)
    helpers = {}
    for fn in candidates:
        if fn.name not in blocked:
            continue
        if fn.name in helpers:
            raise ValueError(f"Ambiguous helper {fn.name} at line {fn.line}")
        helpers[fn.name] = (fn.kind, fn.arguments, fn.body)
    # Never choose an external definition for a map-owned function.
    own = {fn.name for fn in candidates}
    for name, value in library_helpers().items():
        # The timer adapter preserves stable timer identities without serializing handles.
        if name not in own and name != "libNtve_gf_WaitForTimer":
            helpers[name] = value
    return helpers


# Generator budgets, not Galaxy depth limits. Stop runaway fan-out on a single trigger.
MAX_EXPANDED_BYTES = 128 * 1024
MAX_WORKER_BYTES = 256 * 1024


def flatten_calls(body, helpers, defer=None):
    """Expand a finite call path iteratively, using a distinct frame per call site."""
    declarations = []
    sites = []
    active = set()
    output = []
    cost = 0
    temporaries = 0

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
        if re.match(r"\s*return\s*;\s*\S", clean(inner)):
            raise ValueError("unreachable helper body")
        params = arguments(signature)
        if len(params) != len(args) or (kind != "void" and kind not in TYPES):
            raise ValueError("unsupported helper signature")
        if (kind == "void") != (destination is None):
            raise ValueError("expected a direct call or a simple result assignment")
        aliases = {}

        def declare(spec, shape=""):
            match = re.fullmatch(r"(\w+)\s+(\w+)", spec)
            if not match or match[1] not in TYPES.keys() | {
                "playergroup",
                "trigger",
                "timer",
                "sound",
                "actor",
                "region",
                "bank",
                "wave",
                "transmission",
                "transmissionsource",
            }:
                raise ValueError("unsupported nested local or reference")
            key = "uwFrame" + str(len(sites)) + "v" + str(len(aliases))
            if match[2] in aliases:
                raise ValueError("ambiguous helper local")
            aliases[match[2]] = key
            declaration = match[1] + shape + " " + key + ";"
            charge(declaration)
            declarations.append(declaration)
            return key

        for param, arg in zip(params, args):
            emit(declare(param) + " = " + arg + ";")

        def rename(text):
            for m in reversed(list(re.finditer(r"(?<!\.)\b\w+\b", clean(text)))):
                if m[0] in aliases:
                    text = text[: m.start()] + aliases[m[0]] + text[m.end() :]
            return text

        initializers = []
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
            "text": 'StringToText("")',
            "soundlink": "null",
            "transmissionsource": "null",
            "camerainfo": "null",
            "color": "null",
            "timer": "null",
            "trigger": "null",
            "actor": "null",
            "bank": "null",
            "region": "null",
            "sound": "null",
            "wave": "null",
        }
        for raw, masked in lines("\n".join(canonical(parse(inner)))):
            masked = masked.strip()
            if not masked:
                continue
            raw = raw.removeprefix("const ")
            array = re.fullmatch(r"(\w+)((?:\[\d+\])+)\s+(\w+);", raw)
            if array and not statements and array[1] in defaults:
                key = declare(array[1] + " " + array[3], array[2])
                initializers.extend(
                    key + index + " = " + defaults[array[1]] + ";"
                    for index in array_indices(array[2])
                )
                continue
            local = re.fullmatch(r"(\w+)\s+(\w+)\s*(?:=\s*(.+))?;", raw)
            if local and local[1] != "return" and not statements:
                typ, var, initial = local.groups()
                if initial is None and typ not in defaults:
                    raise ValueError("nested local needs an explicit default " + typ)
                key = declare(typ + " " + var)
                # The initializer may itself suspend. Feed it through the same
                # worklist as the body instead of emitting a raw call.
                initializers.append(
                    key + " = " + rename(initial or defaults[typ]) + ";"
                )
                continue
            statements.append(raw)
        text = "\n".join(initializers + [rename("\n".join(statements))])
        # Avoid an extra scope for the common single-return case.
        returns = list(re.finditer(r"\breturn\b", clean(text)))
        if destination and not returns:
            raise ValueError("missing final helper result")
        if (
            len(returns) == 1
            and re.fullmatch(r"return\b[^;]*;\s*", clean(text)[returns[0].start() :])
            and not clean(text)[: returns[0].start()].split("\n")[-1].strip()
        ):
            i = returns[0].start()
            text = text[:i] + (
                destination + " = " + text[i + 6 :].lstrip() if destination else ""
            )
        elif returns:
            flag = declare("bool __uwExit" + str(len(aliases)))
            text = exit_scope(text, destination, flag)
        if re.search(
            r"\bTriggerExecuteWait\b|^\s*\w+(?:\[\d+\])?\s+\w+\s*[;=]",
            clean(text),
            re.MULTILINE,
        ):
            raise ValueError("unsupported helper body " + name)
        return text

    pre, marker, actions = body.partition("// Actions")
    if not marker:
        raise ValueError("custom action section")
    inline, normalized = action_locals("\n".join(canonical(parse(actions))))
    declarations.extend(inline)
    frames = [(None, lines("\n" + normalized))]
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
        temp = f"uwEval{temporaries + 1}"
        split = first_result(line, helpers, temp)
        if split:
            kind, assignment, rest = split
            temporaries += 1
            declaration = f"{kind} {temp};"
            charge(declaration)
            declarations.append(declaration)
            frames.append((None, lines(assignment + "\n" + rest)))
            continue
        match = re.fullmatch(r"\s*(?:(\w+)\s*=\s*)?(\w+)\s*\((.*)\);\s*", token)
        if not match or match[2] not in helpers:
            raise ValueError("suspending expression")
        destination, name = match[1], match[2]
        if name in active:
            if (
                defer
                and not destination
                and not line[match.start(3) : match.end(3)].strip()
            ):
                emit(defer(name))
                continue
            raise ValueError("recursive call to " + name)
        args = arguments(line[match.start(3) : match.end(3)])
        if any(
            set(re.findall(r"\b(\w+)\s*\(", clean(arg))) & helpers.keys()
            for arg in args
        ):
            # Materialize all arguments left to right, including calls with side effects.
            params = arguments(helpers[name][1])
            if len(params) != len(args):
                raise ValueError("argument count mismatch")
            setup = []
            names = []
            for spec, arg in zip(params, args):
                parameter = re.fullmatch(r"(\w+)\s+\w+", spec)
                if not parameter or parameter[1] not in TYPES.keys() | {"playergroup"}:
                    raise ValueError("unsupported nested argument type")
                temporaries += 1
                temp = f"uwEval{temporaries}"
                declaration = parameter[1] + " " + temp + ";"
                charge(declaration)
                declarations.append(declaration)
                setup.append(temp + " = " + arg + ";")
                names.append(temp)
            setup.append(
                (destination + " = " if destination else "")
                + name
                + "("
                + ",".join(names)
                + ");"
            )
            frames.append((None, lines("\n".join(setup))))
            continue
        # Account for each invocation, even if a caller has no local variables.
        charge(line)
        active.add(name)
        sites.append((name, len(frames)))
        frames.append((name, lines(specialize(name, args, destination))))
    return "\n".join(declarations) + "\n" + pre + marker + "\n".join(output), sites


def timer_context(actions, code):
    """Save matches for a timer array as bits, never the transient event handle."""
    match = re.search(
        r"\bEventTimer\(\)\s*==\s*(gv_\w+)\[(\w+)\]((?:\.lv_\w+)*)", clean(actions)
    )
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
        init.append(
            f"if (EventTimer()=={expr}) {{ uwTimerMask=uwTimerMask | (1<<{i}); }}"
        )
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
    from .compiler.timer_wait import lower_timer_waits

    actions, _ = lower_timer_waits(actions[guard.end() :], code)
    inline, actions = action_locals("\n".join(canonical(parse(actions))))
    from .compiler.loop_cursor import player_loops
    actions = sound_waits(player_loops(actions, inline, body))
    for call, line in wait_calls(actions):
        # Check synchronous children against the active worker registry at capture.
        if call in (
            "SoundLengthQueryWait",
            "TriggerWaitForTrigger",
            "PortraitWaitForLoad",
        ):
            continue
        if call not in TRANSMISSIONS and call not in ("Wait", "TriggerExecute") and not (
            film and call in ("UMS_FilmCampaign", "WaitForCutsceneToEnd")
        ):
            raise ValueError(f"untracked suspension {call} at action line {line}")
    timer_init = []
    if "EventTimer(" in actions:
        actions, timer_init = timer_context(actions, code)
    if film:
        actions = instrument(actions)
        actions = re.sub(
            r"(?m)^([ \t]*)WaitForCutsceneToEnd\((CutsceneLastCreated\(\)|"
            + r"(?:lib\w+_)?"
            + PATH
            + r")\);",
            r"\1UMSW_EndFilm(\2);",
            actions,
        )
        for last in reversed(
            list(re.finditer(r"\bCutsceneLastCreated\(\)", clean(actions)))
        ):
            actions = actions[: last.start()] + "UMS_FilmLast()" + actions[last.end() :]
    if re.search(r"\b(?:testConds|runActions|EventTimer|WaitFor\w+)\b", clean(actions)):
        raise ValueError("unsupported event or blocking action")
    if "// Variable Initialization" in pre:
        declarations, initial = pre.split("// Variable Initialization", 1)
        initial = initial.split("// Conditions")[0].strip()
    else:
        declarations, initial = pre.split("// Conditions")[0], ""
    if re.fullmatch(r"\w+\s*=\s*EventPlayer\(\)\s*;", initial):
        actions = initial + "\n" + actions
        initial = ""
    initial = entry_values(name, owner, declarations, initial, actions)
    actions, events = event_values(actions)
    actions, declarations = pin_scroll_controls(actions, declarations)
    sleep_lines = {}
    tree, count = wait_tree(actions, sleep_lines)
    native_points = sum(
        n
        in (
            "SoundLengthQueryWait",
            "TriggerWaitForTrigger",
            "PortraitWaitForLoad",
            "TriggerExecute",
            *TRANSMISSIONS,
        )
        for n, _ in wait_calls(actions)
    )
    if native_points != sum(1 for _ in special_sites(tree, {"barrier", "join", "dialogue"})):
        raise ValueError("unbound native wait or unstable portrait")
    declarations += "\n" + "\n".join(inline)
    reset = []
    locals_, data = wait_locals(declarations, initial + "\n" + actions, reset)
    from .frontend.recovery_ast import image_plan
    image = image_plan(locals_, actions)
    if image and re.search(r"\bDialogDestroy(?:All\s*\(|\s*\(\s*"+re.escape(image["parent"])+r"\b)", clean(code)):
        raise ValueError("temporary image parent may be destroyed")
    if image and ("int", image["id"]) in data:
        data = [("image" if var == image["id"] else kind,var) for kind,var in data]
        data.extend(("int",v) for v in image["inputs"] if ("int",v) not in data)
    else:
        image = None
    if timer_init:
        locals_.append("int uwTimerMask;")
        data.append(("int", "uwTimerMask"))
    for kind, var, expr in events:
        locals_.append(kind + " " + var + ";")
        # A killed event source used only before parking is not a live reference.
        if kind != "unit" or "UMSD_Start(" not in actions or var in actions[actions.index("Wait("):] or "while" in actions.split("UMSD_Start(")[0]:
            data.append((kind, var))
    counts = {}
    fields = []
    # A direct copy of EventPlayer is a slot, even when declared as an integer.
    # Do not remap counters that are subsequently overwritten or incremented.
    masked_actions = clean(actions)
    for kind, var in data:
        writes = re.findall(
            r"(?<!\.)\b" + re.escape(var) + r"\s*(?:=(?!=)|[+\-*/%]=|\+\+|--)",
            masked_actions,
        )
        if is_player_response(var) or (
            kind == "int"
            and len(writes) == 1
            and re.search(
                r"(?<!\.)\b" + re.escape(var) + r"\s*=\s*uwEventPlayer\s*;",
                masked_actions,
            )
        ):
            kind = "player"
        if var == "uwEventDialogControl" or (
            kind == "int"
            and re.search(
                r"\b" + re.escape(var) + r"\s*=\s*uwEventDialogControl\s*;",
                clean(actions),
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

    movies = list(special_sites(tree, {"film"}))
    joins = list(special_sites(tree, {"join"}))
    barriers = list(special_sites(tree, {"barrier"}))
    ai_steps = list(special_sites(tree, {"ai"}))
    audio_steps = list(special_sites(tree, {"audio"}))
    if movies or barriers or audio_steps or list(special_sites(tree, {"dialogue"})):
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
        (
            "        if (uwReal[uwSlot]) { uwDeadline[uwSlot]=TimerGetElapsed(uwClock)+uwDelay; } else { uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay; }"
            if "c_timeReal" in clean(actions) or audio_steps
            else "        uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay;"
        ),
    ]
    lines += [f"        {v}={a}[uwSlot];" for v, a in fields]
    lines += ["        " + item for item in reset]
    if image:
        lines += ["        " + line for line in image["recreate"]]
        lines.append("        uwDataimage1[uwSlot]="+image["id"]+";")
    if ai_steps:
        lines.append(
            "        if (uwAI[uwSlot]) { uwDeadline[uwSlot]=AIGetTime()+uwDelay; }"
        )
    if barriers:
        lines.append(
            "        if ("
            + " || ".join(f"uwPc=={step}" for step in barriers)
            + ") { uwDelay=0.0; }"
        )
    if joins:
        join_test = " || ".join("uwPc==" + str(step) for step in joins)
        lines.append(
            ("        else if (" if barriers else "        if (")
            + join_test
            + ") { if (!UMSW_Rejoin(uwSlot)) { return true; } }"
        )
    if movies:
        condition = " || ".join("uwPc==" + str(step) for step in movies)
        lines += [
            ("        else if (" if joins or barriers else "        if (")
            + condition
            + ") {",
            "            uwGeneration=uwEpoch;",
            "            if (UMS_FilmHandle(uwFilm[uwSlot])==c_cutsceneNone) { uwOwner[uwSlot]=0; uwOverflow+=1; return true; }",
            *[
                f"            if (uwPc=={step}) {{ {identifier}=UMS_FilmHandle(uwFilm[uwSlot]); }}"
                for step, identifier in rebound_movies(tree)
            ],
            "            WaitForCutsceneToEnd(UMS_FilmHandle(uwFilm[uwSlot]));",
            "            if (!UMSW_EndBlock(uwSlot,uwGeneration)) { return true; }",
            "        }",
            "        else if (!UMSW_Sleep(uwSlot,uwDelay)) { return true; }",
        ]
    else:
        lines += [
            ("        else " if joins or barriers else "        ")
            + "if (!UMSW_Sleep(uwSlot,uwDelay)) { return true; }"
        ]
    lines += ["    }", "    else {", "        uwPc=0;"]
    lines += ["        " + line for line in initial.splitlines() + timer_init]
    # Do this only on initial entry. A resumed worker has neither a live
    # bookmark event nor a usable raw cutscene ID.
    if film and "EventCutsceneBookmark" in body and re.search(
        rf"\bTriggerAddEventCutsceneBookmarkFired\(\s*{re.escape(name)}\s*,", clean(code)
    ):
        lines.append(
            f"        if (!UMS_FilmEvent({owner-1},EventCutsceneId(),EventCutsceneBookmark(),EventPlayer())) {{ return true; }}"
        )
    lines += [f"        {v}={expr};" for _, v, expr in events]
    live_units = {}
    if sleep_lines and counts.get("unit"):
        by_line = {}
        try:
            live_after_wait(actions, by_line)
        except ValueError:
            # Unknown control flow must retain all original reference checks.
            pass
        else:
            live_units = {pc: by_line[line] for pc, line in sleep_lines.items() if line in by_line}
    lines += (
        ["    }"] + render_waits(tree, owner, name, fields, live_units=live_units) + ["    return true;", "}"]
    )
    from .frontend.recovery_ast import verify_worker
    worker = "\n".join(lines)
    verify_worker(worker)
    return worker, count, counts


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
        re.finditer(
            r"(?m)^[ \t]*Wait\(([^;\n]+),\s*(c_timeGame|c_timeReal)\);[ \t]*$",
            clean(body),
        )
    )
    if (
        not steps
        or len(matches) != len(steps)
        or len({id(e) for e in steps}) != len(steps)
    ):
        return body, 0
    if any(re.search(r'\bauto\w+|["{}]', body[m.start() : m.end()]) for m in matches):
        return body, 0
    for action, m in reversed(list(zip(steps, matches))):
        statement = f"if (!UMSW_Guard({m[1]}, {m[2]})) {{ return true; }}"
        branch = action.find("SubFunctionType")
        for child in list(action):
            action.remove(child)
        ET.SubElement(
            action, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123"
        )
        if branch is not None:
            action.append(branch)
        ET.SubElement(action, "ScriptCode").text = block(statement)
        body = body[: m.start()] + "    " + statement + body[m.end() :]
    return body, len(steps)


GUARD_RUNTIME = galaxy("WaitGuard")


def delayed_library_entries(root, code, next_owner):
    """Move a single initial game delay to a map worker. Keep the original GUI tail."""
    mask = clean(code)
    changes = []
    extra = []
    for lib in root.findall("Library"):
        prefix = "lib" + lib.get("Id", "") + "_gt_"
        if lib.find("Root") is None or lib.get("Id") == "A55E0401":
            continue
        names = re.findall(
            r"^trigger\s+(" + re.escape(prefix) + r"\w+)\s*;", mask, re.MULTILINE
        )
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
                or calls[ref.get("Id")].find(
                    f"FunctionDef[@Library='Ntve'][@Id='{fid}']"
                )
                is None
                for ref, fid in [(event, "00000120"), (action, "00000242")]
            ):
                continue
            # Declaration, creation and MapInit must be the only references to this handler.
            if len(re.findall(r"\b" + name + r"\b", mask)) != 3:
                continue
            body = re.search(
                r"^bool "
                + name
                + r"_Func\s*\(bool testConds,\s*bool runActions\)\s*\{(.*?)^\}",
                mask,
                re.MULTILINE | re.DOTALL,
            )
            start = re.search(
                r"(?m)^[ \t]*TriggerAddEventMapInit\(" + name + r"\);", mask
            )
            if not body or not start or len(re.findall(r"\bWait\s*\(", body[1])) != 1:
                continue
            gate = re.search(
                r"if\s*\(!runActions\)\s*\{\s*return true;\s*\}\s*(Wait\((\d+(?:\.\d+)?),\s*c_timeGame\);)",
                body[1],
            )
            if not gate or re.search(r"\bEvent\w+\(", body[1]):
                continue
            owner = next_owner + len(extra)
            if owner > MAX_OWNERS:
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
        re.finditer(
            r"^(\w+) (gf_\w+)\s*\(([^;\n]*)\)\s*\{(.*?)^\}",
            mask,
            re.MULTILINE | re.DOTALL,
        )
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
        if re.search(
            r"\b(?:Event\w+|TriggerExecute|TriggerGetCurrent|gf_\w+)\s*\(", body
        ):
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
        if owner > MAX_OWNERS:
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
        worker = worker.replace(
            f"bool UMSW_Run{owner}()", f"bool UMSW_Run{owner}({declaration})"
        )
        # Never schedule the helper on a fresh game. Its entry is for an existing saved frame.
        uid = f"{0xAB225000 + owner:08X}"
        if root.find(f"Element[@Id='{uid}']") is not None:
            raise ValueError("Helper ID collision")
        for ref in original:
            node.remove(ref)
        ET.SubElement(node, "FunctionCall", Type="FunctionCall", Id=uid)
        call = ET.SubElement(root, "Element", Type="FunctionCall", Id=uid)
        ET.SubElement(
            call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123"
        )
        ET.SubElement(call, "ScriptCode").text = block(invoke)
        edits.extend(
            [
                (m.start(), m.start(), f"bool UMSW_Run{owner}({declaration});\n"),
                (m.start(4), m.end(4), "\n    " + invoke + "\n"),
            ]
        )
        extra.append(
            (owner, name, worker, num, counts, ",".join(defaults[t] for t, _ in params))
        )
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
        joins = worker.count("UMSW_Call(uwSlot,")
        if joins:
            report.append(
                f"ChildContinuation\t{joins}\t{name} (requires one managed child)"
            )
        report.append(
            ("HelperWait" if args else "LibraryInitWait") + f"\t{n - joins}\t{name}"
        )
    return install, callbacks


def expand_waits(root, code, cinema=False, local_code="", local_files=None, regions=()):
    """Replace supported trigger actions only in the generated components copy."""
    if local_files is not None:
        local_code = "\n".join(local_files.values())
    pin_fields(root, code)
    order = gui_order(root)
    names = re.findall(r"^trigger\s+(gt_\w+)\s*;", clean(code), re.MULTILINE)
    if len(names) != len(order) or len(names) != len(set(names)):
        raise ValueError(
            "GUI order differs from generated trigger declarations. Re-export a clean map."
        )
    if len(names) > MAX_OWNERS:
        raise ValueError(f"Expanded supports {MAX_OWNERS} map triggers.")
    nodes = trigger_nodes(names, root)
    helpers = helper_graph(code, local_code)
    code, library = delayed_library_entries(root, code, len(names) + 1)
    code, standalone = helper_entries(
        root, code, helpers, len(names) + len(library) + 1
    )
    workers = {}
    specialized = set()
    guarded = 0
    unsafe = []
    skipped = 0
    report = []
    source = code + "\n" + local_code
    entries = list(custom_entries(source, helpers))
    writable, mirrors = editable_callbacks(root, code, local_files, entries)
    from .compiler.recursive import RecursiveEntries

    recursion = RecursiveEntries(
        len(names) + len(library) + len(standalone) + len(entries) + 1,
        source,
        cinema,
        flatten_calls,
        wait_worker,
    )
    custom, report = bind_local_entries(
        writable,
        entries,
        helpers,
        workers,
        len(names) + len(library) + len(standalone) + 1,
        source,
        cinema,
        recursion.expand,
        wait_worker,
    )
    from .compiler.custom import lazy_callbacks
    private = lazy_callbacks(source, custom) if custom else {}
    code = sync_callbacks(code, local_files, writable, mirrors, custom)
    unstable = set()
    for handle, callback, line in entries:
        if callback in custom:
            continue
        if (
            handle
            and len(re.findall(r"\b" + handle + r"\s*=(?!=)", clean(source))) == 1
        ):
            unsafe.append(handle)
            report.append(
                f"Blocked\t0\t{callback} while active on {handle} (line {line})"
            )
        else:
            unstable.add(callback)
            report.append(
                f"Unsupported\ttrigger\t{callback}\tNo stable trigger handle at line {line}"
            )
    code, observed = instrument_dynamic(root, code, local_files, unstable, report)
    if observed:
        helpers = helper_graph(code, "\n".join((local_files or {}).values()))
    pattern = (
        r"^bool (gt_\w+)_Func\s*\(bool testConds,\s*bool runActions\)\s*\{(.*?)^\}"
    )
    matches = list(re.finditer(pattern, code, re.MULTILINE | re.DOTALL))
    if [m[1] for m in matches] != names:
        # Only accept a permutation when all three sets match exactly.
        declared = {"gt_" + (node.findtext("Identifier") or "") for node in order}
        by_name = {m[1]: m for m in matches}
        if len(matches)==len(names) and declared==by_name.keys()==set(names):
            matches = [by_name[name] for name in names]
    if [m[1] for m in matches] != names:
        raise ValueError(
            "Expected editor-generated trigger functions in declaration order."
        )
    patches = []
    boundaries = {}
    if any("// Actions" not in m[2] for m in matches):
        from .frontend.recovery_ast import index
        parsed = index(code)
        if not parsed["errors"]:
            boundaries = {parsed["functions"][owner][2]: guard
                          for start, cond, guard, end, owner in parsed["preambles"]
                          if not clean(code[start+1:cond]).strip()}
    present = {e.get("Id") for e in root.findall("Element")}
    for owner, m in enumerate(matches, 1):
        name, body = m.groups()
        if "// Actions" not in body and name + "_Func" in boundaries:
            offset = boundaries[name + "_Func"] - m.start(2)
            if 0 <= offset < len(body):
                body = body[:offset] + "// Actions\n" + body[offset:]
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
        if not count and not nested and not cinema_count and not any(wait_calls(body)) and lower_blocking_fades(body)==body:
            continue
        node = nodes[name]
        try:
            if "libA55E0401_gf_LoadUMS(" in body:
                raise ValueError("initialization trigger")
            prologue = body.partition("// Actions")[0]
            if any(wait_calls(prologue)) or (
                set(re.findall(r"\b(\w+)\s*\(", clean(prologue))) & helpers.keys()
            ):
                raise ValueError("suspension before trigger actions")
            expanded, chain = recursion.expand(body, helpers) if nested else (body, [])
            expanded = lower_blocking_fades(expanded)
            if cinema:
                cinema_count = sum(
                    n in ("UMS_FilmCampaign", "WaitForCutsceneToEnd")
                    for n, _ in wait_calls(expanded)
                )
            count = len(re.findall(r"\bWait\s*\(", clean(expanded)))
            from .compiler.timer_wait import lower_timer_waits

            expanded, converted = lower_timer_waits(expanded, code)
            count += converted
            worker, num, counts = wait_worker(name, expanded, owner, code, cinema)
            if converted:
                report.append(f"TimerCondition\t{converted}\t{name}")
            joins = worker.count("UMSW_Call(uwSlot,")
            barriers = sum(
                n
                in (
                    "SoundLengthQueryWait",
                    "TriggerWaitForTrigger",
                    "PortraitWaitForLoad",
                )
                for n, _ in wait_calls(expanded)
            )
            audio = worker.count("uwDelay=SoundLengthSync(")
            if audio:
                report.append(f"EstimatedAudio\t{audio}\t{name} (remaining time only)")
            if "if (!UMS_FilmEvent(" in worker:
                marks = len(re.findall(rf"\bTriggerAddEventCutsceneBookmarkFired\(\s*{re.escape(name)}\s*,", clean(code)))
                report.append(f"BookmarkGuard\t{marks}\t{name}")
            dialogue = worker.count("UMSW_LineTime(uwSlot,")
            if dialogue:
                report.append(f"TransmissionContinuation\t{dialogue}\t{name} (estimated remaining speech)")
            if num != count + cinema_count + joins + barriers + audio * 2 + dialogue:
                raise ValueError("unmatched waits")
            if chain and len(worker.encode("utf8")) > MAX_WORKER_BYTES:
                raise ValueError(f"worker exceeds {MAX_WORKER_BYTES} bytes")
            for target, depth in chain:
                specialized.add(target)
                report.append(f"InlinedCall\t{depth}\t{name} -> {target}")
        except (ValueError, RecursionError) as exc:
            skipped += count + cinema_count
            unsafe.append(name)
            report.append(
                f"Blocked\t{count + cinema_count}\t{name} while active ({exc})"
            )
            guarded_body, n = (
                guard_waits(root, node, body) if "LoadUMS(" not in body else (body, 0)
            )
            if n:
                patches.append((m.start(2), m.end(2), guarded_body))
                guarded += n
                report.append(f"GuardedWait\t{n}\t{name} (cancel only)")
            if count + cinema_count > n or nested:
                report.append(f"NativeWait\t{count + cinema_count - n}\t{name} ({exc})")
            continue
        worker, invoke = entry_bridge(worker, owner)
        uid = f"{0xAB180000 + owner:08X}"
        if uid in present:
            raise ValueError("Wait action ID collision.")
        for act in node.findall("Action"):
            node.remove(act)
        ET.SubElement(node, "Action", Type="FunctionCall", Id=uid)
        call = ET.SubElement(root, "Element", Type="FunctionCall", Id=uid)
        ET.SubElement(
            call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123"
        )
        ET.SubElement(call, "ScriptCode").text = block(invoke)
        pos = m.start(2) + body.index("// Actions")
        patches.append(
            (
                pos,
                m.end(2),
                f"// Actions\n    if (!runActions) {{ return true; }}\n    {invoke}\n    return true;\n",
            )
        )
        workers[owner] = (name, worker, num, counts)
        if barriers:
            report.append(
                f"LoadBarrier\t{barriers}\t{name} (requires restored resources)"
            )
        if joins:
            report.append(
                f"ChildContinuation\t{joins}\t{name} (requires one managed child)"
            )
        if cinema_count:
            report.append(f"FilmContinuation\t{cinema_count}\t{name}")
        if count:
            report.append(f"ResumableWait\t{count}\t{name}")
    # Declaration order defines owners, but patches use source offsets.
    patches.sort(key=lambda patch: patch[0])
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
        r"^bool (lib\w+_gt_\w+)_Func\s*\([^;\n]*\)\s*\{(.*?)^\}",
        code,
        re.MULTILINE | re.DOTALL,
    ):
        if lib[1].startswith("libA55E0401_"):
            continue
        direct = list(wait_calls(lib[2]))
        nested = {
            name
            for name in re.findall(r"\b(\w+)\s*\(", clean(lib[2]))
            if name in helpers
        }
        n = len(direct) + len(nested)
        if n:
            if not re.search(r"\btrigger\s+" + lib[1] + r"\s*;", clean(code)):
                raise ValueError(f"No observable library trigger handle for {lib[1]}")
            unsafe.append(lib[1])
            skipped += n
            report.append(f"LibraryWait\t{n}\t{lib[1]} (outside map triggers)")
    for target, entry in recursion.entries.items():
        report.append(f"RecursiveEntry\t{entry[0]}\t{target}")
    install, callbacks = extra_entries(
        workers, library + standalone + list(recursion.entries.values()), report
    )
    if not workers and not guarded and not unsafe and not observed:
        return code, "", "\n".join(report) + "\n"
    refresh = [pair for group in custom.values() for pair in group]
    for owner, (name, _, _, widths) in workers.items():
        if "region" in widths:
            report.append(f"RegionFrame\t{owner}\t{name}\t{len(regions)} placed IDs, dynamic regions defer capture")
    runtime = frame_io(workers, skipped, unsafe, install_lazy(install,mirrors,custom,private), refresh, observed, regions)
    if guarded:
        runtime += "\n" + GUARD_RUNTIME
    if callbacks:
        runtime += "\n" + "\n".join(callbacks)
    return code, runtime, "\n".join(report) + "\n"


def prune_actions(root):
    """Remove detached action trees that make SC2 mark a clean copy dirty on open."""
    ephemeral = {"FunctionCall", "Param", "Comment"}
    nodes = {(e.get("Type"), e.get("Id")): e for e in root.findall("Element")}
    pending = [root.find("Root")] + [
        n for (kind, _), n in nodes.items() if kind not in ephemeral
    ]
    used = set()
    while pending:
        parent = pending.pop()
        for ref in parent.iter():
            if ref is parent or (
                ref.get("Library") and ref.get("Library") != root.get("Id")
            ):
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
