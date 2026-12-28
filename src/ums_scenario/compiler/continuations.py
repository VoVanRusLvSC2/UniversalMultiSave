"""Build the suspension tree and emit guarded Galaxy continuation branches."""

import re
from ..analysis.call_graph import TRANSMISSIONS, wait_calls
from ..source import clean, arguments
from .locals import FrameStores
from .parked import IDLE
from .sound import LITERAL_LINK
from ..templates import galaxy


def wait_tree(body, sleep_lines=None, bank_lines=None):
    """Assign continuation positions to structured statements in emission order."""
    from .entry import bank_barriers
    banks = bank_barriers(body)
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
            if sleep_lines is not None:
                sleep_lines[count] = line_no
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
        elif line=="SoundWait(uwCue47,0.0,c_soundOffsetEnd);":
            count += 1
            stack[-1].append((count, ("barrier", line, "if (uwCue47!=null) { "+line+" }")))
        elif line_no in banks and line.startswith("BankWait("):
            count += 1
            if bank_lines is not None:
                bank_lines[count] = line_no
            replay = f"if ({banks[line_no]}!=null) {{ {line} }}"
            stack[-1].append((count, ("barrier", line, replay)))
        elif token.startswith("BankWait("):
            raise ValueError(f"unbound BankWait at action line {line_no}")
        elif token.partition("(")[0] in IDLE and token.endswith(");"):
            count += 1
            stack[-1].append((count, ("barrier", line, line)))
        elif re.fullmatch(r"UMSW_Audio\(.*\);", token):
            count += 1
            stack[-1].append((count, ("audio", arguments(line[11:-2]))))
        elif re.fullmatch(
            r"(?:SoundLengthQueryWait\(\)|PortraitWaitForLoad\((?:(?:lib\w+_)?gv_\w+|PortraitGetTriggerControl\(uwPortrait47C\d+\))\)|TriggerWaitForTrigger\((?:lib\w+_)?(?:gt|gv)_\w+,\s*(?:true|false)\));",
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


def render_waits(nodes, owner, trigger, fields, indent="    ", live_units=None, loop=False, stores=None, handoffs=None, claims=()):
    """Skip completed statements until the saved wait, then continue normally."""
    result = []
    pending = []
    if stores is None:
        stores = FrameStores(owner,{},0)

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
            handoff = handoffs.get(head) if handoffs else None
            if handoff:
                resume=galaxy("ResumeHandoff").replace("@pc",str(head)).replace("@owner",str(owner))
                if handoff[1] is None:
                    resume=resume.replace("@create;","uwHandoff[uwSlot]; uwHandoff[uwSlot]=0;")
                else:
                    resume=resume.replace("@create",handoff[1])
                for line in resume.splitlines():
                    emit(line)
            elif barrier:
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
            if film and body[1].startswith("UMSW_EndFilm("):
                expr = body[1][len("UMSW_EndFilm(") : -2]
                emit(f"    uwMovieId={expr};")
            emit(f"    uwSlot=UMSW_Park({owner},{head},uwDelay,{trigger});")
            emit("    if (uwSlot>0) {")
            if claims:
                from .visual_waits import park_children
                for pin in park_children(claims, head):
                    emit("        "+pin)
            if handoff:
                emit("        uwHandoff[uwSlot]=uwHandoffNew;")
                emit("        uwHandoffChild[uwSlot]="+str(handoff[0]).lower()+";")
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
            values = {}
            for name, array in (fields[head] if isinstance(fields,dict) else fields):
                # A local can refer to a dead unit between two assignments.
                # Explicitly clear unused slots on every park, including reuse.
                value = name
                if (live_units and head in live_units and re.fullmatch(r"uwData(?:unit|actor)\d+", array)
                        and name.split("[")[0] not in live_units[head] and name not in live_units[head]):
                    value = "null"
                values[array] = value
            for write in stores.writes(values):
                emit("        "+write)
            if film:
                if body[1].startswith("UMSW_EndFilm("):
                    emit("        uwFilm[uwSlot]=UMS_FilmSlot(uwMovieId);")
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
                        f"    if (uwMovieId!=c_cutsceneNone) {{ WaitForCutsceneToEnd(uwMovieId); }}"
                    )
                else:
                    emit("    " + body[1])
                emit("    if (!UMSW_EndBlock(uwSlot,uwGeneration)) { return true; }")
            else:
                emit("    if (!UMSW_Sleep(uwSlot,uwDelay)) { return true; }")
                if handoff:
                    emit("    if (uwSlot>0) { uwHandoff[uwSlot]=0; }")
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
                from .loop_cursor import loop_end
                end = loop_end(nodes[i-2] if i>=2 else None, loop)
                emit(f"    if (uwPc>0) {{ IntLoopBegin(uwLoop[uwSlot],{end}); }} // cursor resume")
                inside = True
            emit("    " + guard_header(label, children) + " {")
            result.extend(
                render_waits(children, owner, trigger, fields, indent + "        ", live_units, inside, stores, handoffs, claims)
            )
            emit("    }")
        emit("}")
    flush()
    return result
