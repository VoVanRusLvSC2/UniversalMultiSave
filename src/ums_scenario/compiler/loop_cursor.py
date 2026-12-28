"""Convert suspension-aware loop operands before constructing worker frames."""
import json
import re

from ..native import core


def any_of(terms):
    return core.frame_any(list(terms))


def pin_bounds(actions, body, parked):
    if "IntLoopBegin" not in actions:
        return actions
    from ..frontend.recovery_ast import _parser_input, _worker_parser
    vm, _ = _worker_parser()
    result = vm.get("umsLoopBounds")(_parser_input("bool Test(){\n"+actions+"\n}"))
    lowered, slots = core.pin_bounds(actions, body, list(map(tuple, json.loads(result or "[]"))))
    parked.extend(slots)
    return lowered


def loop_end(previous, nested):
    return core.loop_end(previous if isinstance(previous, str) else "", bool(nested))


def player_loops(actions, declarations, source):
    """Lower suspended GUI player enumeration to a group snapshot and one-based index."""
    from ..parser.statements import parse, canonical
    from ..parser.lexer import tokens
    from ..analysis.call_graph import wait_calls
    if "PlayerGroupLoopBegin" not in actions:
        return actions

    def substitute(text, current):
        items = list(tokens(text))
        for i in reversed(range(len(items)-2)):
            if (items[i].text in ("PlayerGroupLoopCurrentDeprecated", "PlayerGroupLoopCurrent")
                    and items[i+1].text == "(" and items[i+2].text == ")"):
                text = text[:items[i].start]+current+text[items[i+2].end:]
        return text

    def lower(block, current=None):
        for i, stmt in enumerate(block):
            if current:
                stmt.header = substitute(stmt.header,current)
            if stmt.children is None:
                continue
            if re.sub(r"\s+", "",stmt.header) != "for(;!PlayerGroupLoopDone();PlayerGroupLoopStep())":
                lower(stmt.children,current)
                continue
            body = "\n".join(canonical(stmt.children))
            if not any(wait_calls(body)) and "UMSW_" not in body:
                continue
            start = re.fullmatch(r"PlayerGroupLoopBegin\((.+)\);",block[i-1].header) if i else None
            if not start or i+1 >= len(block) or block[i+1].header != "PlayerGroupLoopEnd();":
                raise ValueError("unpaired player loop across a wait")
            group, cursor = f"uwPlayers{stmt.line}", f"uwIndex{stmt.line}"
            if group in source or cursor in source:
                raise ValueError("player cursor name collision")
            declarations.extend([f"playergroup {group};", f"int {cursor};"])
            block[i-1].header = f"{group} = PlayerGroupCopy({start[1]});"
            stmt.header = f"for ({cursor} = 1; {cursor} <= PlayerGroupCount({group}); {cursor} += 1)"
            block[i+1].header = f"{group} = null;"
            lower(stmt.children,f"PlayerGroupPlayer({group}, {cursor})")

    tree = parse(actions)
    lower(tree)
    return "\n".join(canonical(tree))
