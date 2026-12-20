"""Backward liveness for structured statements, including loop back edges."""

import re

from ..parser.statements import canonical, parse
from ..source import clean

SUSPEND = re.compile(
    r"\b(?:Wait|UMS_FilmCampaign|UMSW_EndFilm|TriggerExecute|SoundLengthQueryWait|TriggerWaitForTrigger|PortraitWaitForLoad|UMSW_Audio|TransmissionSendForPlayer(?:Select)?)\s*\("
)


def live_after_wait(source):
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

    visit(parse(source), set(), set(), set())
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
