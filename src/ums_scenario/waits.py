"""Compile resumable call frames and wait continuations."""

import re
import xml.etree.ElementTree as ET

from .parser.lexer import tokens
from .analysis.call_graph import custom_entries, functions, suspending, wait_calls
from .analysis.dependencies import library_helpers
from .compiler.worker import MAX_WORKER_BYTES, timer_context, wait_worker
from .compiler.locals import array_indices
from .compiler.parked import constant_extents, IDLE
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
from .compiler.entry import entry_bridge
from .compiler.custom import install_lazy
from .compiler.exits import exit_scope
from .compiler.expressions import first_result
from .compiler.frames import MAX_OWNERS, frame_io
from .compiler.visual_waits import lower_blocking_fades
from .parser.statements import canonical, parse
from .source import TYPES, arguments, block, clean, gui_order, trigger_nodes
from .templates import galaxy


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
    source = code+"\n"+local_code
    from .compiler.recursive import HelperGraph
    helpers = HelperGraph(candidates)
    from .analysis.region_readers import map_readers
    helpers.region_readers = map_readers(candidates)
    for fn in candidates:
        if fn.name not in blocked:
            continue
        if fn.name in helpers:
            raise ValueError(f"Ambiguous helper {fn.name} at line {fn.line}")
        body = constant_extents(fn.body,source)
        helpers[fn.name] = (fn.kind, fn.arguments, body)
    # Never choose an external definition for a map-owned function.
    own = {fn.name for fn in candidates}
    for name, value in library_helpers().items():
        # The timer adapter preserves stable timer identities without serializing handles.
        if name not in own and name != "libNtve_gf_WaitForTimer":
            helpers[name] = value
    return helpers


# Generator budgets, not Galaxy depth limits. Stop runaway fan-out on a single trigger.
MAX_EXPANDED_BYTES = 128 * 1024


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
    local_indices = set(re.findall(r"(?m)^\s*(?:int|byte)\s+(\w+)\s*;",clean(pre+"\n"+"\n".join(inline))))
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
        split = first_result(line, helpers, temp, local_indices)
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
        if name in active or (getattr(defer,"split",None) and defer.split(name)):
            if defer and (not destination or (getattr(defer,"split",None) and helpers[name][0]=="bool")):
                deferred = defer(name,args,destination) if destination else defer(name,args)
                for step in deferred.splitlines():
                    emit(step)
                continue
            raise ValueError("recursive call to " + name)
        # Account for each invocation, even if a caller has no local variables.
        charge(line)
        active.add(name)
        sites.append((name, len(frames)))
        frames.append((name, lines(specialize(name, args, destination))))
    return "\n".join(declarations) + "\n" + pre + marker + "\n".join(output), sites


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


def delayed_library_entries(root, code, next_owner, readers=(), shape_inputs=None):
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
            worker, num, counts = wait_worker(f"uwMap[{owner}]", text, owner, readers=readers, shape_inputs=shape_inputs)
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


def helper_entries(root, code, helpers, next_owner, shape_inputs=None):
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
            worker, num, counts = wait_worker("TriggerGetCurrent()", flat, owner, readers=helpers.region_readers, shape_inputs=shape_inputs)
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
        install.append(f'    if (uwMap[{owner}]==null) {{ uwMap[{owner}]=TriggerCreate("{fn}"); }}')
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


def expand_waits(root, code, cinema=False, local_code="", local_files=None, regions=(), doodads=(), worker_triggers=None, startup_regions=(), markers=(), staged_bindings=None, library_loops=None, control_locals=None, frame_controls=None, wait_control_sites=None, shape_inputs=None, scroll_labels=None, screen_callbacks=None):
    """Replace supported trigger actions only in the generated components copy."""
    overlays={}
    staging={}
    from .analysis.frame_controls import FrameBindings
    inferred_slots = FrameBindings()
    scroll_checks = []
    timed_markers = set()
    screens = {}
    def bound_worker(*args,**kwargs):
        result=wait_worker(*args, readers=helpers.region_readers, shape_inputs=shape_inputs, markers=markers, timed_markers=timed_markers, staging=staging, overlays=overlays, staged_bindings=staged_bindings, frame_controls=frame_controls, inferred_slots=inferred_slots, **kwargs)
        if result[2].get("doodad") and not doodads:
            raise ValueError("unresolved placed doodad")
        return result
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
    code, library = delayed_library_entries(root, code, len(names) + 1, helpers.region_readers, shape_inputs)
    code, standalone = helper_entries(
        root, code, helpers, len(names) + len(library) + 1, shape_inputs
    )
    workers = {}
    specialized = set()
    guarded = 0
    unsafe = []
    skipped = 0
    report = []
    source = code + "\n" + local_code
    if markers:
        markers=tuple(field for field in markers if field not in local_code)
        if any(f.name in {"PingSetPosition","PingLastCreated","libNtve_gf_CreatePingFacingAngle"}
               for f in functions(source)):
            markers=()
        if markers and "PingSetPosition" in code and not any(
                n in source for n in ("UMSP50_", "umsp50", "UMSM50_", "umsm50", "uwMarkerSerial", "uwMarkerRef")):
            from .rewind import persistent_arrays
            persistent_arrays(code,scalar=True,strict="readback",finite=timed_markers)
    entries = list(custom_entries(source, helpers))
    writable, mirrors = editable_callbacks(root, code, local_files, entries)
    from .compiler.recursive import RecursiveEntries

    recursion = RecursiveEntries(
        len(names) + len(library) + len(standalone) + len(entries) + 1,
        source,
        cinema,
        flatten_calls,
        bound_worker,
    )
    live_controls = {}
    custom, report = bind_local_entries(
        writable,
        entries,
        helpers,
        workers,
        len(names) + len(library) + len(standalone) + 1,
        source,
        cinema,
        recursion.expand,
        bound_worker,
        control_locals=control_locals, live_controls=live_controls,
    )
    from .compiler.custom import lazy_callbacks
    private = lazy_callbacks(source, custom) if custom else {}
    if worker_triggers is not None and "TriggerCreate" in source:
        # A closed, eventless callback with no suspension has no worker
        # slot. Its handle still owns logical execution/evaluation counts.
        suspending = {callback for _, callback, _ in entries}
        from .frontend.recovery_ast import index as recovery_index
        for callback, handle in recovery_index(source).get("closedLazy", ()):
            if callback not in suspending:
                worker_triggers[handle]=(callback,None)
                continue
            if callback not in private or len(custom[callback])!=1:
                continue
            owner, bound = custom[callback][0]
            if handle==bound and owner in workers and workers[owner][0]==handle:
                worker_triggers[handle]=(callback,owner)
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
        previous_entries = recursion.entries.copy()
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
            from .compiler.screen_wait import eligible_include
            plans = screens if screen_callbacks is not None and eligible_include(local_code, expanded) else None
            worker, num, counts = bound_worker(name, expanded, owner, code, cinema, screen_plans=plans)
            if converted:
                report.append(f"TimerCondition\t{converted}\t{name}")
            joins = worker.count("UMSW_Call(uwSlot,")
            barriers = sum(
                n
                in (
                    *IDLE, "SoundWait", "BankWait", "SoundLengthQueryWait",
                    "TriggerWaitForTrigger",
                    "PortraitWaitForLoad",
                )
                for n, _ in wait_calls(expanded)
            )
            if counts.get("actor"):
                report.append(f"EstimatedActor\t{counts['actor']}\t{name} factory only, animation phase unavailable")
            audio = worker.count("uwDelay=SoundLengthSync(")
            if audio:
                report.append(f"EstimatedAudio\t{audio}\t{name} (remaining time only)")
            if "if (!UMS_FilmEvent(" in worker:
                marks = len(re.findall(rf"\bTriggerAddEventCutsceneBookmarkFired\(\s*{re.escape(name)}\s*,", clean(code)))
                report.append(f"BookmarkGuard\t{marks}\t{name}")
            dialogue = worker.count("UMSW_LineTime(uwSlot,")
            if dialogue:
                report.append(f"TransmissionContinuation\t{dialogue}\t{name} (estimated remaining speech)")
            # Each original SoundWait already contributes one barrier.
            # Adjacent play/wait pairs add exactly one length-query step.
            if num != count + cinema_count + joins + barriers + audio + dialogue:
                raise ValueError("unmatched waits")
            if chain and len(worker.encode("utf8")) > MAX_WORKER_BYTES:
                raise ValueError(f"worker exceeds {MAX_WORKER_BYTES} bytes")
            if "unit uwLastUnit47;" in worker:
                report.append(f"LastUnitContinuation\t{owner}\t{name}\tSaved live unit register in straight-line wait runs")
            if "bool uwSkip47Active=false;" in worker:
                report.append(f"SkipContinuation\t{owner}\t{name}\tRestore active skip scope and audience. Prior skip votes unavailable.")
            if "bool uwScreenResume=false;" in worker:
                report.append(f"ScreenContinuation50\t{owner}\t{name}\tNativeLib slot rebound for delayed fade. Visual timing approximate.")
            if "bool uwMarkerResume=false;" in worker:
                report.append(f"MarkerContinuation\t{owner}\t{name}\tResume with stored marker instead of the native last-created ID")
            for target, depth in chain:
                specialized.add(target)
                report.append(f"InlinedCall\t{depth}\t{name} -> {target}")
        except (ValueError, RecursionError) as exc:
            recursion.entries = previous_entries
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
    from .analysis.residual import helper_waits
    for status, n, helper, reason in helper_waits(
        code, patches, specialized.union(recursion.entries), (local_files or {}).values()
    ):
        report.append(f"{status}\t{n}\t{helper} ({reason})")
        if status == "NativeWait":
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
    declarations = []
    if library_loops:
        from .compiler.library_loops import lower
        declarations, startups, library_callbacks = lower(
            workers, code, source, len(names)+1, library_loops, wait_worker, report)
        install.extend(startups)
        callbacks.extend(library_callbacks)
    if not workers and not guarded and not unsafe and not observed:
        return code, "", "\n".join(report) + "\n"
    refresh = [pair for group in custom.values() for pair in group]
    for owner, (name, _, _, widths) in workers.items():
        # Report only committed workers. A trial compilation may have
        # succeeded before a later check discarded its callback.
        for variable, cell, source_field in inferred_slots.get(owner, ()):
            if wait_control_sites is not None and name in names:
                proof = (scroll_labels or {}).get(source_field)
                if proof:
                    steps = inferred_slots.steps.get(owner, {}).get(source_field)
                    if steps and proof[1:3] == (name+"_Func", variable):
                        scroll_checks.append((owner, cell, source_field, steps))
                        wait_control_sites.setdefault(source_field, []).append(name + "_Func")
                else:
                    wait_control_sites.setdefault(source_field, []).append(name + "_Func")
            report.append(f"WaitControl48\t{owner}\t{name}\t{variable}\t{cell}")
        if widths.get("motion"):
            report.append(f"MotionPanel48\t{owner}\t{name}\tInvocation-local timed panel and constructor inputs")
        for shape in ("localcircle", "localrect"):
            if shape in widths:
                report.append(f"PortableRegion\t{owner}\t{name}\t{widths[shape]} {shape} slots by realized geometry")
        if "region" in widths:
            report.append(f"RegionFrame\t{owner}\t{name}\t{len(regions)} placed IDs, dynamic identities require the original match (4096 distinct regions), shape edits not rewound")
    independent_clock = any("GameSetMissionTimePaused" in src and
                            any(t.text=="GameSetMissionTimePaused" for t in tokens(src))
                            for src in (code,local_code) if src)
    from .compiler.overlay import active_overlays
    overlays = active_overlays(workers, overlays, report)
    from .compiler.screen_wait import finalize
    screen = finalize(screens, workers, screen_callbacks, report)
    runtime = frame_io(workers, skipped, unsafe, install_lazy(install,mirrors,custom,private),
                       refresh, observed, regions, independent_clock,doodads,startup_regions,staging,live_controls,overlays,window_report=report,scroll_checks=scroll_checks,screen=screen)
    if declarations:
        runtime = "\n".join(declarations) + "\n" + runtime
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
