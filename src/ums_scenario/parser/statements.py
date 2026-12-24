"""Parse the statement structure of a suspending block, keeping expressions intact."""

import re
from dataclasses import dataclass

from .lexer import pairs, tokens


@dataclass(slots=True)
class Statement:
    header: str
    line: int
    children: list | None = None


def parse(source):
    items = list(tokens(source))
    brackets = pairs(items)

    def fragment(a, b):
        out = []
        for j in range(a, b):
            t = items[j]
            if j > a and t.start > items[j - 1].end:
                previous = items[j - 1]
                if not (
                    t.text == ";"
                    or (
                        t.text == "("
                        and previous.kind == "name"
                        and previous.text != "return"
                    )
                    or (t.text == ")" and previous.text == "(")
                ):
                    out.append(" ")
            out.append(t.text)
        return "".join(out)

    def one(i, end):
        first = items[i]
        if first.text == "{" and brackets[i] == i + 1:
            return Statement("", first.line), i + 2
        word = first.text
        if word in ("if", "while", "for", "else", "do", "switch"):
            j = i + 1
            if word == "else" and j < end and items[j].text == "if":
                word = "else if"
                j += 1
            header = word
            if word not in ("else", "do"):
                if j >= end or items[j].text != "(":
                    raise ValueError(f"Expected condition on line {first.line}")
                stop = brackets[j] + 1
                header += " " + fragment(j, stop)
                j = stop
            if j >= end:
                raise ValueError(f"Missing body on line {first.line}")
            if items[j].text == "{":
                children = sequence(j + 1, brackets[j])
                j = brackets[j] + 1
            else:
                child, j = one(j, end)
                children = [child]
                if (
                    child.header.startswith("if ")
                    and j < end
                    and items[j].text == "else"
                ):
                    raise ValueError(
                        f"Use braces around nested condition on line {first.line}"
                    )
            if word == "do":
                if j + 1 >= end or items[j].text != "while" or items[j + 1].text != "(":
                    raise ValueError(f"Expected while after do on line {first.line}")
                stop = brackets[j + 1] + 1
                header += " " + fragment(j + 1, stop)
                if stop >= end or items[stop].text != ";":
                    raise ValueError("Missing do terminator")
                j = stop + 1
            return Statement(header, first.line, children), j
        j = i
        while j < end:
            t = items[j].text
            if t == ";" or (word in ("case", "default") and t == ":"):
                return Statement(fragment(i, j + 1), first.line), j + 1
            if t == "{":
                raise ValueError(f"Unsupported scope on line {first.line}")
            j = (brackets[j] if t in ("(", "[") else j) + 1
        raise ValueError(f"Missing semicolon on line {first.line}")

    def sequence(i, end):
        body = []
        while i < end:
            stmt, i = one(i, end)
            if stmt.header:
                body.append(stmt)
        return body

    return sequence(0, len(items))


def do_body(nodes, condition):
    """Test the do-condition on continue, leaving inner loops independent."""
    for node in nodes:
        if node.header == "continue;":
            yield Statement(
                "if (!" + condition + ")", node.line, [Statement("break;", node.line)]
            )
        if node.children and node.header.startswith(("if ", "else")):
            yield Statement(
                node.header, node.line, list(do_body(node.children, condition))
            )
        elif node.header.startswith("switch ") and any(
            t.text == "continue"
            for line in canonical(node.children)
            for t in tokens(line)
        ):
            raise ValueError("continue inside a switch in a do loop")
        else:
            yield node


def canonical(nodes):
    """Produce one logical statement per line for the GUI code generator."""
    for index, stmt in enumerate(nodes):
        if stmt.header.startswith("do "):
            body = canonical(list(do_body(stmt.children, stmt.header[3:])))
            yield "while (true) {"
            yield from body
            yield "if (!" + stmt.header[3:] + ") { break; }"
            yield "}"
        elif stmt.header.startswith("switch "):
            selector = stmt.header[7:]
            # Only read simple variables, preserving single evaluation of effectful expressions.
            if not re.fullmatch(r"\(\s*\w+\s*\)", selector):
                raise ValueError("switch selector has side effects")
            branches = []
            for item in stmt.children:
                if item.header.endswith(":"):
                    branches.append((item.header[:-1], []))
                elif not branches:
                    raise ValueError("statement before case")
                else:
                    branches[-1][1].append(item)
            labels = []
            emitted = False
            for i, (label, body) in enumerate(branches):
                if label.startswith("case "):
                    labels.append(selector + " == " + label[5:])
                    if not body and i + 1 < len(branches):
                        continue
                if not body or body[-1].header != "break;":
                    raise ValueError("switch fallthrough")
                lines = list(canonical(body[:-1]))
                if any("break;" in line for line in lines):
                    raise ValueError("conditional switch break")
                if (
                    label == "default"
                    and emitted
                    and not labels
                    and i + 1 == len(branches)
                ):
                    yield "else {"
                elif label.startswith("case "):
                    yield (
                        ("else " if emitted else "")
                        + "if ("
                        + " || ".join(labels)
                        + ") {"
                    )
                    labels = []
                    emitted = True
                else:
                    raise ValueError("invalid switch order")
                yield from lines
                yield "}"
        elif stmt.children is None:
            yield stmt.header
        elif (
            len(stmt.children) == 1
            and (
                index + 1 == len(nodes)
                or not nodes[index + 1].header.startswith("else")
            )
            and stmt.header.startswith("if ")
            and stmt.children[0].header.startswith(
                ("return ", "return;", "break;", "continue;")
            )
        ):
            yield stmt.header + " { " + stmt.children[0].header + " }"
        else:
            yield stmt.header + " {"
            yield from canonical(stmt.children)
            yield "}"
