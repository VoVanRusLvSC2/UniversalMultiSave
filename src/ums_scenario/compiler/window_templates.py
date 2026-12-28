"""Recognize compatible timer window constructors across map restarts."""

from ..native import core
from ..source import shape


def window_templates(code):
    """Match complete AST siblings, including indexed and pre-styled windows."""
    if "TimerWindowCreate" not in code:
        return {}
    from ..frontend.recovery_ast import _query, _parser_input

    origins = _query("umsWindowOrigins", _parser_input(code), core.window_styles())
    return core.window_templates(origins or "[]")


guarded_constructor = core.guarded_constructor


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
    from ..frontend.recovery_ast import SourcePositions
    from ..frontend.recovery_ast import _query, _parser_input
    header = "void WindowRelease() "
    code = header + body
    masked = _parser_input(code)
    sites = _query("umsWindowRetirements", masked, json.dumps(paths), destroy)
    if sites is None:
        raise ValueError("Cannot verify owned handle releases in the game script")
    positions = SourcePositions(masked)
    for start, end, address in sorted(json.loads(sites), reverse=True):
        start = positions(start)
        end = positions(end)
        if not code.startswith(destroy, start):
            raise ValueError("Handle release source range changed")
        code = (code[:start] + f"{{ if ({address}>0) {{ {destroy}({address}); {address}=0; }} }}"
                + code[end:])
    return code[len(header):]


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
        self.clocks, self.layouts = core.window_startup(self.origins, self.recipes, set(startup_timers))
        for family in self.records:
            if self.origins[family] in startup_timers:
                self.clocks[family.replace("[]","[i0]")] = self.origins[family]

    def describe(self, path, mode, reason, report):
        if path in self.direct:
            reason = "AST guarded window, timer binding, existence and per-player visibility"
        if path in self.checked:
            mode, reason = "Supported", "Private countdown window. Presence and per-player visibility checked against "+self.checked[path]
        if shape(path) in self.recipes and self.recipes[shape(path)] is None and path not in self.direct:
            reason = "Conflicting timer window constructors. Cannot choose a clock or layout for recreation."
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
