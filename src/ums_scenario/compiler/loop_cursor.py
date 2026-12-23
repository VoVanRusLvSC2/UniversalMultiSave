"""Carry the native integer loop cursor across a fresh trigger invocation."""
import re


def any_of(terms):
    """Bound AST depth for wide disjunctions without changing evaluation order."""
    values = list(terms)
    while len(values) > 12:
        values = ["(" + " || ".join(values[i:i+12]) + ")"
                  for i in range(0, len(values), 12)]
    return " || ".join(values)


def pin_bounds(actions,body,parked):
    if "IntLoopBegin" not in actions:
        return actions
    import json
    from ..frontend.recovery_ast import _parser_input, _worker_parser
    vm,_=_worker_parser()
    result=vm.get("umsLoopBounds")(_parser_input("bool Test(){\n"+actions+"\n}"))
    lines=actions.splitlines()
    for line,start,end in json.loads(result or "[]"):
        if not lines[line-1].strip().startswith("IntLoopBegin(") or "uwBound47" in body:
            raise ValueError("ambiguous loop bound")
        lo,hi=f"uwBound47Start{line}",f"uwBound47End{line}"
        lines[line-1]=f"{lo}={start};\n{hi}={end};\nIntLoopBegin({lo},{hi});"
        parked.extend([("int",lo),("int",hi)])
    return "\n".join(lines)


def loop_end(previous, nested):
    if not nested and isinstance(previous,str):
        bound=re.fullmatch(r"IntLoopBegin\(uwBound47Start(\d+),uwBound47End\1\);",previous)
        if bound:
            return "uwBound47End"+bound[1]
    match = isinstance(previous, str) and re.fullmatch(
        r"IntLoopBegin\(\s*(-?\d+)\s*,\s*(-?\d+)\s*\);", previous
    )
    if nested or not match or int(match[1]) > int(match[2]):
        raise ValueError("unresolved or nested integer loop across suspension")
    return match[2]


def cursor_fields(workers):
    conditions = []
    for owner, (_, code, _, _) in workers.items():
        steps = re.findall(r"uwLoop\[uwSlot\]=IntLoopCurrent\(\); // cursor (\d+)", code)
        if steps:
            test = any_of(f"uwStep[i]=={step}" for step in steps)
            conditions.append(f"(uwOwner[i]=={owner} && ({test}))")
    if not conditions:
        return []
    return [
        "    if (" + any_of(conditions) + ") {",
        '        if (save) { UMS_SaveInt(key+"loop",uwLoop[i]); UMS_SaveBool(key+"hasLoop",true); }',
        '        else if (UMS_LoadBool(key+"hasLoop")) { uwLoop[i]=UMS_LoadInt(key+"loop"); }',
        '        else { uwOwner[i]=0; }',
        '    }',
    ]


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
