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


def owned_windows(source, windows, excluded=(), *, origins=None, records=None):
    """Only retire local handles with one non-escaping creator in this project."""
    import json
    from ..frontend.recovery_ast import _worker_parser, _parser_input
    candidates = [path for path, body in windows.items()
                  if body and path.split("[")[0] not in excluded]
    # Let the AST compare every branch even when textual templates differ.
    record_candidates = [path for path in windows if "." in path and
                         path.split(".")[0].split("[")[0] not in excluded] if records is not None else []
    if not (candidates or record_candidates) or set(excluded).intersection({"TimerWindowLastCreated","TimerWindowDestroyAll"}):
        return set()
    vm, _ = _worker_parser()
    result = dict(json.loads(vm.get("umsOwnedWindows")(_parser_input(source), json.dumps(candidates), json.dumps(sorted(excluded)))))
    if record_candidates:
        query = vm.get("umsRecordWindows")
        proven = query(_parser_input(source), json.dumps(record_candidates), json.dumps(sorted(excluded)))
        for family, timer, recipe in json.loads(proven):
            if timer.split(".")[0].split("[")[0] in excluded:
                continue
            windows[family] = recipe
            records[family] = recipe
            result[family] = timer
    if origins is not None:
        origins.update(result)
    return set(result)


def unused_windows(source, candidates, excluded):
    """Only slot writes contained in a single unreferenced editor action."""
    import json
    from ..frontend.recovery_ast import _query, _parser_input
    if not candidates or {"TimerWindowLastCreated", "TriggerCreate"}.intersection(excluded):
        return {}
    rows = _query("umsUnusedTimerWindows", _parser_input(source), json.dumps(sorted(candidates)),
                  json.dumps(sorted(excluded)))
    return {name: (owner, width) for name, owner, width in json.loads(rows)}


def close_releases(code, report):
    """Clear destroyed handles in game-only helper bodies and wait workers."""
    paths = sorted({row.split("\t")[3] for row in report.splitlines()
                    if row.startswith("WindowVacancy49\tTimerWindow\t")})
    boards = sorted({row.split("\t")[3] for row in report.splitlines()
                     if row.startswith("BoardRelease50\tint\t")})
    families = [("TimerWindowDestroy", paths), ("BoardDestroy", boards), ("UMSX_BoardDestroy", boards)]
    families = [(name, fields) for name, fields in families if fields and name in code]
    if not families:
        return code
    # Parsing the full embedded mod here would allocate a second map AST.
    # Isolate complete top-level bodies, then query only matching bodies.
    from ..parser.lexer import tokens
    depth = 0
    pieces = []
    cursor = 0
    for token in tokens(code):
        if token.text == "{":
            if depth == 0:
                start = token.start
            depth += 1
        elif token.text == "}":
            depth -= 1
            if depth == 0:
                body = code[start:token.end]
                for name, fields in families:
                    if name in body and any(p.split("[")[0].split(".")[0] in body for p in fields):
                        body = _release_body(body, fields, name)
                if body != code[start:token.end]:
                    pieces.append(code[cursor:start])
                    pieces.append(body)
                    cursor = token.end
    if depth:
        raise ValueError("Unbalanced game script during window release verification")
    return "".join(pieces) + code[cursor:]


def _release_body(body, paths, destroy="TimerWindowDestroy"):
    import json
    from bisect import bisect_left
    from ..frontend.recovery_ast import _query, _parser_input
    header = "void WindowRelease() "
    code = header + body
    masked = _parser_input(code)
    sites = _query("umsWindowRetirements", masked, json.dumps(paths), destroy)
    if sites is None:
        raise ValueError("Cannot verify owned handle releases in the game script")
    extra = [i + m.start() for i,m in enumerate(re.finditer(r"[\U00010000-\U0010ffff]", masked))]
    for start, end, address in sorted(json.loads(sites), reverse=True):
        start -= bisect_left(extra,start)
        end -= bisect_left(extra,end)
        if not code.startswith(destroy, start):
            raise ValueError("Handle release source range changed")
        code = (code[:start] + f"{{ if ({address}>0) {{ {destroy}({address}); {address}=0; }} }}"
                + code[end:])
    return code[len(header):]


def startup_window_clocks(origins, templates, startup, layouts=None):
    """Match fixed, per-seat and global timer references to startup contracts."""
    from ..parser.lexer import tokens, pairs
    clocks = {}
    for family, origin in origins.items():
        recipe = templates[family]
        stream = list(tokens(recipe))
        end = pairs(stream)[1]
        args = arguments(recipe[stream[1].end:stream[end].start])
        if len(args)!=4 or args[0]!=origin or origin not in startup:
            continue
        if not all(x in {"true","false"} for x in args[2:]):
            continue
        title = list(tokens(args[1]))
        if len(title)!=4 or title[0].text!="StringExternal" or not title[2].text.startswith('"'):
            continue
        path = family.replace("[]","[i0]")
        if path.endswith("[i0]") != args[0].endswith("[i0]"):
            continue
        assignment = "; "+path+" = TimerWindowLastCreated();"
        suffix = recipe[stream[end].end:].strip()
        borders = {assignment + f" TimerWindowShowBorder(TimerWindowLastCreated(), {flag});"
                   for flag in ("true", "false")}
        if suffix != assignment and suffix not in borders:
            if not suffix.startswith(assignment):
                continue
            # Recovery has proved the paired layout. Independently validate the
            # serialized calls and save their arguments for package verification.
            tail = list(tokens(suffix[len(assignment):]))
            ends = pairs(tail)
            parts = []
            offset = 0
            for name in ("TimerWindowSetStyle", "TimerWindowSetAnchor"):
                if offset+1 >= len(tail) or tail[offset].text != name or tail[offset+1].text != "(":
                    break
                stop = ends[offset+1]
                if stop+1 >= len(tail) or tail[stop+1].text != ";":
                    break
                values = arguments(suffix[len(assignment):][tail[offset+1].end:tail[stop].start])
                if not values or values[0] != "TimerWindowLastCreated()":
                    break
                parts.append(values[1:])
                offset = stop+2
            if len(parts)!=2 or offset!=len(tail):
                continue
            style, anchor = parts
            if (len(style)!=2 or len(anchor)!=3 or not style[0].startswith("c_timerWindowStyle")
                    or not style[0].isidentifier() or style[1] not in {"true","false"}
                    or not anchor[0].startswith("c_anchor") or not anchor[0].isidentifier()
                    or not all(v.removeprefix("-").isdecimal() for v in anchor[1:])):
                continue
            if layouts is not None:
                layouts[path] = ",".join(style+anchor)
        clocks[path] = args[0]
    return clocks


class WindowPlan:
    """Resolve competing ownership claims before assigning a window codec."""

    def __init__(self, source, scripts, expanded):
        from ..frontend.recovery_ast import private_countdowns

        self.recipes = window_templates(source) if expanded else {}
        self.origins = {}
        self.records = {}
        self.owned = owned_windows(source, self.recipes, scripts.include_names,
                                   origins=self.origins, records=self.records)
        private = private_countdowns(source) if expanded else {}
        self.direct = {w: args for w, args in private.items() if w not in scripts.include_names
                       and args[0] not in scripts.include_names}
        self.timers = {args[0] for args in self.direct.values()}
        retired = private_countdowns(source, retire=True) if self.timers else {}
        self.retired = {args[0] for args in retired.values()} & self.timers
        self.checked = {w: args[0] for w, args in self.direct.items() if args[0] in self.retired}
        self.idle = unused_windows(source, self.recipes.keys() - self.owned - self.direct.keys(),
                                   scripts.include_names | scripts.include_actions)
        self.layouts = {}
        self.clocks = {}

    def bind(self, startup_timers):
        self.clocks = startup_window_clocks(self.origins, self.recipes, startup_timers, self.layouts)
        for family in self.records:
            if self.origins[family] in startup_timers:
                self.clocks[family.replace("[]","[i0]")] = self.origins[family]

    def describe(self, path, mode, reason, report):
        if path in self.direct:
            reason = "AST guarded window, timer binding, existence and per-player visibility"
        if path in self.checked:
            mode, reason = "Supported", "Private countdown window. Presence and per-player visibility checked against "+self.checked[path]
        if self.recipes.get(shape(path)):
            reason = "Generated builder and per-player visibility"
            if shape(path) in self.owned:
                report.append(f"WindowVacancy49\tTimerWindow\t{path}\t{shape(path)}")
                reason = "Owned window. Constructor, vacancy and visibility checked. Clock and property closure pending"
                if path in self.clocks:
                    if shape(path) in self.records:
                        import json
                        recipe = json.dumps(self.records[shape(path)], ensure_ascii=True)
                        report.append(f"WindowRecord50\tTimerWindow\t{path}\t{recipe}")
                    if path in self.layouts:
                        report.append(f"WindowLayout49\tTimerWindow\t{path}\t{self.layouts[path]}")
                    report.append(f"WindowClock49\tTimerWindow\t{path}\t{self.clocks[path]}")
                    mode = "Supported"
                    reason = "Owned window. Fixed localized constructor, startup timer binding, vacancy and per-seat visibility checked. Timer binding verified through constructor journal"
        return mode, reason
