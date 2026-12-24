"""Recognize compatible timer window constructors across map restarts."""

import re

from ..source import PATH, arguments, clean, shape


def _window_layout(recipe):
    create, tail = recipe.split("); ", 1)
    args = arguments(create[len("TimerWindowCreate("):])
    if len(args) != 4 or not re.fullmatch(r'StringExternal\("[^"]*"\)',args[1]):
        return recipe
    tail=re.sub(r"\s*TimerWindowShowBorder\(TimerWindowLastCreated\(\),\s*(?:true|false)\);","",tail)
    return args[0], args[2], args[3], tail


def _recipes(code):
    """Extract timer-window builders whose arguments are stable across map restarts."""
    origins = {}
    if "TimerWindowCreate" in code and "TimerLastStarted" in code:
        import json
        from ..frontend.recovery_ast import _worker_parser, _parser_input
        vm, _ = _worker_parser()
        pairs = vm.get("umsWindowOrigins")(_parser_input(code))
        for i,timer,field,recipe in json.loads(pairs or "[]"):
            if recipe:
                yield field, recipe
            else:
                origins[i]=(timer,field)
    lines = code.splitlines()
    for i, line in enumerate(lines[:-1]):
        if not line.strip().startswith("TimerWindowCreate("):
            continue
        field = re.fullmatch(
            r"\s*(" + PATH + r")\s*=\s*TimerWindowLastCreated\(\);", lines[i + 1]
        )
        if not field:
            continue
        path = field[1]
        assignment = lines[i+1].strip()
        if i in origins and shape(origins[i][1])==shape(path):
            timer, path = origins[i]
            line = line.replace("TimerLastStarted()",timer,1)
            assignment = path+" = TimerWindowLastCreated();"
        args = arguments(line.strip()[18:-2])
        if len(args) != 4 or not re.fullmatch(PATH, args[0]):
            continue
        body = [line.strip(), assignment]
        for x in lines[i + 2 : i + 16]:
            if x.strip() in ("}", "return true;") or "TimerWindowCreate(" in x:
                break
            if re.match(
                r"\s*TimerWindow(?:Set\w+|ShowBorder|ShowProgressBar)\(", x
            ) and (path in x or "TimerWindowLastCreated()" in x):
                body.append(x.strip())
        template = " ".join(body).replace(
            path + "=TimerWindowLastCreated()", path + " = TimerWindowLastCreated()"
        )
        for j, index in enumerate(re.findall(r"\[(\w+)\]", path)):
            template = re.sub(r"\b" + index + r"\b", "i" + str(j), template)
        if re.search(
            r"\b(?:lv_|auto|Event|Trigger|Random|gf_)\w+",
            re.sub(r"gv_\w+(?:\.\w+|\[\w+\])*", "", clean(template)),
        ):
            continue
        yield path, template


def window_templates(code):
    """Merge matching constructor shapes, rejecting conflicting clock or layout choices."""
    table = {}
    for path, template in _recipes(code):
        if shape(path) in table and table[shape(path)] != template:
            previous = table[shape(path)]
            # Multiple localized titles are recoverable from the per-instance
            # journal. The timer, flags and every style call must still agree.
            if previous is not None:
                if _window_layout(previous) != _window_layout(template):
                    table[shape(path)] = None
                else:
                    table[shape(path)] = re.sub(
                        r"\s*TimerWindowShowBorder\(TimerWindowLastCreated\(\),\s*(?:true|false)\);","",previous)
        else:
            table[shape(path)] = template
    return table


def guarded_constructor(recipe, target):
    """Use the returned ID. LastCreated may still refer to an unrelated window on failure."""
    from ..parser.lexer import tokens, pairs
    stream=list(tokens(recipe))
    end=pairs(stream)[1]
    create=recipe[:stream[end].end]
    owner=arguments(recipe[stream[1].end:stream[end].start])[0]
    bind=next(i for i in range(end+2,len(stream)) if stream[i].text==";")
    tail=recipe[stream[bind].end:]
    for i in range(len(stream)-3,bind,-1):
        if stream[i].text=="TimerWindowLastCreated" and stream[i+1].text=="(" and stream[i+2].text==")":
            base=stream[bind].end
            tail=tail[:stream[i].start-base]+target+tail[stream[i+2].end-base:]
    return (f'if ({owner}!=null) {{ {target}={create}; }} '
            f'if ({target}>0) {{ {tail} }} else {{ '
            'DataTableSetString(true,"UMS.VerifyError","Window creation failed "+k); }')
