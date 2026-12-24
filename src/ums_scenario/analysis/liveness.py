"""Backward liveness for structured statements, including loop back edges."""

import re

from ..parser.statements import canonical, parse
from ..source import clean

SUSPEND = re.compile(
    r"\b(?:Wait|UnitWaitUntilIdle|UnitGroupWaitUntilIdle|UMS_FilmCampaign|UMSW_EndFilm|TriggerExecute|SoundLengthQueryWait|TriggerWaitForTrigger|SoundWait|BankWait|PortraitWaitForLoad|UMSW_Audio|TransmissionSendForPlayer(?:Select)?)\s*\("
)


def loop_overwrites(nodes):
    """Prove that a counted loop overwrites every subsequently addressable index.

    A read with an unknown index, an escaped array, or a conditional/interruptible
    writer invalidates the proof. Only local arrays can use this result.
    """
    ranges = {}
    unknown = set()
    writers = {}
    def scan(block, bound=None):
        for i, stmt in enumerate(block):
            text = re.sub(r"\s+", "", clean(stmt.header))
            current = None
            if (i and i+1 < len(block) and text == "for(;!IntLoopDone();IntLoopStep())"
                    and block[i+1].header == "IntLoopEnd();"):
                begin = re.fullmatch(r"IntLoopBegin\((\d+),(\d+)\);",
                                     re.sub(r"\s+", "", block[i-1].header))
                if begin and int(begin[1]) <= int(begin[2]):
                    current = int(begin[1]), int(begin[2])
            if stmt.children is not None:
                scan(stmt.children, current)
            for m in re.finditer(r"\b(\w+)\[([^\]]+)\]", text):
                name, index = m.groups()
                limits = (int(index), int(index)) if index.isdecimal() else (
                    bound if index == "IntLoopCurrentDeprecated()" else None)
                if limits is None or text[m.end():].startswith("["):
                    unknown.add(name)
                else:
                    ranges.setdefault(name, []).extend(limits)
            if current and stmt.children:
                for step in stmt.children:
                    if step.children is not None or re.search(
                            r"\b(break|continue|return|IntLoopBegin|IntLoopEnd)\b", step.header):
                        break
                    if SUSPEND.search(clean(step.header)):
                        break
                    assignment = re.fullmatch(
                        r"(\w+)\[IntLoopCurrentDeprecated\(\)\]=(?!=)(.+);",
                        re.sub(r"\s+", "", clean(step.header)))
                    if assignment:
                        name = assignment[1]
                        if (not re.search(r"\b"+re.escape(name)+r"\b", assignment[2])
                                and not any(re.search(r"\b"+re.escape(name)+r"\b", prev.header)
                                            for prev in stmt.children[:stmt.children.index(step)])):
                            writers.setdefault(id(block[i-1]), {})[name] = current
    scan(nodes)
    # Every mention must index the array, including uses as call arguments.
    statements = list(canonical(nodes))
    text = clean("\n".join(statements))
    for name in ranges:
        if re.search(r"\b"+re.escape(name)+r"\b(?!\s*\[)", text):
            unknown.add(name)
    return {key:{n for n,(lo,hi) in group.items() if n not in unknown and n in ranges
                 and lo <= min(ranges[n]) and hi >= max(ranges[n])}
            for key, group in writers.items()}


def live_after_wait(source, by_line=None):
    """Gather variables whose current value may be read after a suspension."""
    live = set()

    def names(s):
        return set(re.findall(r"(?<!\.)\b[A-Za-z_]\w*", clean(s)))

    def visit(nodes, after, stop, again):
        before = set(after)
        i = len(nodes)
        while i:
            i -= 1
            node = nodes[i]
            header = node.header
            if node.children is None:
                if header == "break;":
                    before = set(stop)
                elif header == "continue;":
                    before = set(again)
                elif header.startswith(("return ", "return;")):
                    before = names(header)
                else:
                    if SUSPEND.search(clean(header)):
                        live.update(before)
                        if by_line is not None:
                            # A loop node can be visited repeatedly before the
                            # back edge converges. Keep every possible read.
                            by_line.setdefault(node.line, set()).update(before)
                    before.difference_update(overwrites.get(id(node), ()))
                    write = re.fullmatch(r"(\w+)\s*=(?!=)(.*);", header)
                    if write:
                        before.discard(write[1])
                        before |= names(write[2])
                    else:
                        before |= names(header)
            elif header.startswith(("while ", "for ")):
                start = before | names(header)
                while True:
                    extended = start | visit(node.children, start, before, start)
                    if extended == start:
                        break
                    start = extended
                before = start
            elif header.startswith(("else", "if ")):
                join = before
                before = set() if header == "else" else set(join)
                while True:
                    before |= names(node.header) | visit(
                        node.children, join, stop, again
                    )
                    if node.header.startswith("if "):
                        break
                    if i == 0:
                        raise ValueError("unpaired else")
                    i -= 1
                    node = nodes[i]
            else:
                raise ValueError("unlowered liveness branch")
        return before

    root = parse(source)
    overwrites = loop_overwrites(root) if "IntLoopBegin" in source else {}
    visit(root, set(), set(), set())
    return live


def empty_handle(source, name, kind):
    """Prove that the same empty handle definition dominates each wait."""
    allowed = {"null"} if kind == "actor" else {"null", "TransmissionSource()"}
    write = re.compile(re.escape(name) + r"\s*=(?!=)\s*(.*);")
    outcomes = set()

    def visit(nodes, value):
        for node in nodes:
            header = clean(node.header)
            if SUSPEND.search(header):
                outcomes.add(value)
            if node.children is not None:
                # A nested block can replace this handle or execute multiple times.
                dirty = any(
                    re.search(r"\b" + name + r"\s*=(?!=)", clean(line))
                    for line in canonical(node.children)
                )
                loop = node.header.startswith(("while ", "for ", "do "))
                visit(node.children, None if dirty and loop else value)
                if dirty:
                    value = None
            else:
                hit = write.fullmatch(header)
                if hit:
                    value = hit[1] if hit[1] in allowed else None
                elif re.search(r"\b" + name + r"\b", header):
                    value = None

    visit(parse(source), None)
    return next(iter(outcomes)) if len(outcomes) == 1 else None

def refine_unit_cells(source, fields, sleep_lines, live, required):
    """Refine only proven constant subscripts. Keep a whole array on uncertainty."""
    import json
    from ..frontend.recovery_ast import _parser_input, _worker_parser

    cells = [var for var, slot in fields if "[" in var and re.fullmatch(r"uwDataunit\d+", slot)]
    if not cells or not live:
        return
    prefix = "umsLiveCell47_"
    while prefix in source:
        prefix += "_"
    aliases = {var: prefix + str(i) for i, var in enumerate(cells)}
    vm, _ = _worker_parser()
    split = json.loads(vm.get("umsUnitCells")(_parser_input(source), json.dumps(list(aliases.items()))))
    if not split:
        return
    analysis, roots = split
    by_line = {}
    try:
        live_after_wait(analysis, by_line)
    except ValueError:
        return
    for pc, names in live.items():
        reads = by_line.get(sleep_lines[pc])
        if reads is None:
            continue
        extra = required.get(pc, ())
        for root in roots:
            if root not in names or root in extra or root in reads:
                continue
            names.remove(root)
            names.update(var for var, name in aliases.items() if var.partition("[")[0] == root
                         and (name in reads or var in extra))
