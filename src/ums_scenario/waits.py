"""Compile resumable call frames and wait continuations."""

import math
import re
import xml.etree.ElementTree as ET
from itertools import product

from .parser.lexer import tokens
from .analysis.call_graph import TRANSMISSIONS, custom_entries, functions, suspending, wait_calls
from .analysis.dependencies import library_helpers
from .analysis.liveness import live_after_wait
from .compiler.locals import array_indices, wait_locals, shared_slots, FrameStores
from .compiler.parked import idle_calls, constant_extents, private_timers, IDLE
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
from .compiler.entry import entry_bridge, entry_values, event_values, is_player_response
from .compiler.custom import install_lazy
from .compiler.exits import exit_scope
from .compiler.expressions import first_result
from .compiler.frames import MAX_OWNERS, frame_io
from .compiler.visual_waits import lower_blocking_fades, pin_scroll_controls
from .compiler.sound import LITERAL_LINK, sound_waits, sound_references
from .films import instrument
from .parser.statements import canonical, parse
from .source import PATH, TYPES, arguments, block, clean, fields, gui_order, trigger_nodes
from .templates import galaxy

from .compiler.continuations import (
    wait_tree, rebound_movies, special_sites, sites, ranges, guard_header, render_waits,
)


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
MAX_WORKER_BYTES = 256 * 1024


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


def timer_context(actions, code):
    """Save matches for a timer array as bits, never the transient event handle."""
    match = re.search(
        r"\bEventTimer\(\)\s*==\s*(gv_\w+)\[(\w+)\]((?:\.lv_\w+)*)", clean(actions)
    )
    if not match:
        return actions, []
    path = match[1] + "[i0]" + match[3]
    size = next(
        (
            int(d[0][1])
            for v, t, d in fields(code)
            if v == path and t == "timer" and len(d) == 1
        ),
        0,
    )
    if not 1 <= size <= 30:
        return actions, []
    init = ["uwTimerMask=0;"]
    for i in range(size):
        expr = path.replace("[i0]", f"[{i}]")
        init.append(
            f"if (EventTimer()=={expr}) {{ uwTimerMask=uwTimerMask | (1<<{i}); }}"
        )
    return actions[: match.start()] + f"((uwTimerMask & (1<<{match[2]}))!=0)" + actions[
        match.end() :
    ], init


def wait_worker(name, body, owner, code="", film=False, *, readers=(), markers=(), staging=None, staged_bindings=None, control_locals=(), control_slots=None):
    """Build a trigger worker without reevaluating original GUI conditions."""
    if "// Actions" not in body:
        raise ValueError("blocking call or custom prologue")
    pre, actions = body.split("// Actions", 1)
    guard = re.match(r"\s*if\s*\(!runActions\)\s*\{\s*return true;\s*\}", actions)
    if not guard:
        raise ValueError("custom action guard")
    from .compiler.timer_wait import lower_timer_waits

    from .compiler.marker_wait import marker_resume
    actions, marker_bound = marker_resume(actions[guard.end():],() if "uwMarkerResume" in pre else markers)
    actions, _ = lower_timer_waits(actions, code)
    inline, actions = action_locals("\n".join(canonical(parse(actions))))
    from .compiler.loop_cursor import player_loops
    actions = sound_waits(player_loops(actions, inline, body))
    actions, parked = idle_calls(actions, body)
    from .compiler.loop_cursor import pin_bounds
    actions = pin_bounds(actions,body,parked)
    for call, line in wait_calls(actions):
        # Check synchronous children against the active worker registry at capture.
        if call in (
            *IDLE, "SoundWait", "BankWait", "SoundLengthQueryWait",
            "TriggerWaitForTrigger",
            "PortraitWaitForLoad",
        ):
            continue
        if call not in TRANSMISSIONS and call not in ("Wait", "TriggerExecute") and not (
            film and call in ("UMS_FilmCampaign", "WaitForCutsceneToEnd")
        ):
            raise ValueError(f"untracked suspension {call} at action line {line}")
    timer_init = []
    from .compiler.entry import entry_only_timer
    direct_timer = entry_only_timer(actions)
    if "EventTimer(" in actions and not direct_timer:
        actions, timer_init = timer_context(actions, code)
    if film:
        from .films import dialog_waits
        actions = dialog_waits(instrument(actions))
        actions = re.sub(
            r"(?m)^([ \t]*)WaitForCutsceneToEnd\((CutsceneLastCreated\(\)|"
            + r"(?:lib\w+_)?"
            + PATH
            + r")\);",
            r"\1UMSW_EndFilm(\2);",
            actions,
        )
        for last in reversed(
            list(re.finditer(r"\bCutsceneLastCreated\(\)", clean(actions)))
        ):
            actions = actions[: last.start()] + "UMS_FilmLast()" + actions[last.end() :]
    if re.search(r"\b(?:testConds|runActions|WaitFor\w+)\b", clean(actions)) or (
        not direct_timer and re.search(r"\bEventTimer\b", clean(actions))
    ):
        raise ValueError("unsupported event or blocking action")
    if "// Variable Initialization" in pre:
        declarations, initial = pre.split("// Variable Initialization", 1)
        initial = initial.split("// Conditions")[0].strip()
    else:
        declarations, initial = pre.split("// Conditions")[0], ""
    if re.fullmatch(r"\w+\s*=\s*EventPlayer\(\)\s*;", initial):
        actions = initial + "\n" + actions
        initial = ""
    declarations = constant_extents(declarations, code)
    timers = private_timers(declarations, initial, actions)
    rectangles = set()
    initial = entry_values(name, owner, declarations, initial, actions, timers, rectangles)
    actions, events = event_values(actions, direct_timer)
    from .compiler.parked import bank_aliases
    actions = bank_aliases(actions,declarations,code)
    actions, declarations = pin_scroll_controls(actions, declarations)
    from .compiler.visual_waits import pin_portrait_controls, transient_panel
    actions, panel_replay = transient_panel(actions,body,parked)
    actions, declarations = pin_portrait_controls(actions, declarations)
    from .compiler.models import model_plans, model_locals, replay_models
    actions, models = model_plans(actions,declarations+"\n"+"\n".join(inline))
    from .compiler.models import borrowed_actors, cleanup_model
    actions = cleanup_model(actions, models)
    from .compiler.lifetimes import lifetime_models
    actions = lifetime_models(actions,models)
    actions, borrowed, actor_replay = borrowed_actors(actions, declarations+"\n"+"\n".join(inline))
    sound_flags=[]
    actions, sounds = sound_references(actions,declarations+"\n"+"\n".join(inline),sound_flags)
    from .compiler.unit_register import pin_unit
    actions, declarations = pin_unit(actions, declarations, code)
    from .compiler.skip_scope import skip_scope
    actions, skip_fields = skip_scope(actions, declarations + initial + code)
    sleep_lines = {}
    tree, count = wait_tree(actions, sleep_lines)
    native_points = sum(
        n
        in (
            *IDLE, "SoundWait", "BankWait", "SoundLengthQueryWait",
            "TriggerWaitForTrigger",
            "PortraitWaitForLoad",
            "TriggerExecute",
            *TRANSMISSIONS,
        )
        for n, _ in wait_calls(actions)
    )
    if native_points != sum(1 for _ in special_sites(tree, {"barrier", "join", "dialogue"})):
        raise ValueError("unbound BankWait" if "BankWait(" in actions else "unbound native wait or unstable portrait")
    declarations += "\n" + "\n".join(inline)
    reset = []
    from .frontend.recovery_ast import dialog_group
    group = dialog_group(declarations, actions) if count == 3 else None
    scalars = []
    audiences = []
    locals_, data = wait_locals(declarations, initial + "\n" + actions, reset, models, timers, sounds,
                                group["owner"] if group else None, {a["name"] for a in borrowed}, scalars, audiences)
    for j, var in enumerate(sorted(rectangles)):
        if ("region",var) not in data:
            continue
        data.remove(("region",var))
        low, high = f"uwRect47Min{j}",f"uwRect47Max{j}"
        for point,fn in [(low,"RegionGetBoundsMin"),(high,"RegionGetBoundsMax")]:
            locals_.append(f"point {point};")
            data.append(("point",point))
            initial += f"\n{point}={fn}({var});"
        reset.append(f"{var}=RegionRect(PointGetX({low}),PointGetY({low}),PointGetX({high}),PointGetY({high}));")
    for item in borrowed:
        unit = item["unit"]
        if item.get("synthetic"):
            locals_.append(f"unit {unit};")
        for field in item["values"]:
            locals_.append(f"string {field};")
            data.append(("string",field))
        if ("unit",unit) not in data:
            data.append(("unit",unit))
        locals_.append(f'int {item["mask"]};')
        data.append(("int",item["mask"]))
    if group:
        data.extend((t, v) for t, v in group["inputs"] if (t, v) not in data)
        data.extend(("popup", path) for path in group["dialogs"])
    model_locals(models,locals_,data)
    for flag in sound_flags:
        locals_.append(f"bool {flag};")
        data.append(("bool",flag))
    for kind, var in parked:
        typ = "sound" if kind=="waitsound" else kind
        locals_.append(f"{typ} {var};")
        data.append((kind, var))
    from .frontend.recovery_ast import image_plan
    image = image_plan(locals_, actions)
    if image and re.search(r"\b(?:UMSL47_)?DialogDestroy(?:All\s*\(|\s*\(\s*"+re.escape(image["parent"])+r"\b)", clean(code)):
        from .frontend.recovery_ast import parent_recipe
        parent = image["parent"]
        proof = parent_recipe(code,parent,with_claim=True)
        if not proof:
            raise ValueError("temporary image parent may be destroyed")
        build, claim = proof
        foreign = f' || !UMSL47_Owns("{claim}",false,{parent})' if claim else ""
        key = f'"UMS47.D."+IntToString({parent})'
        image["registered"] = True
        image["recreate"][:0] = [
            f"if ({parent}<=0 || !DataTableValueExists(true,{key}) || !DataTableGetBool(true,{key}){foreign}) {{",
            *build, "}",
        ]
    if image and ("int", image["id"]) in data:
        data = [("image" if var == image["id"] else kind,var) for kind,var in data]
        data.extend(("int",v) for v in image["inputs"] if ("int",v) not in data)
    else:
        image = None
    if timer_init:
        locals_.append("int uwTimerMask;")
        data.append(("int", "uwTimerMask"))
    if any(kind=="unit" for kind,_,_ in events):
        live_events = live_after_wait(actions)
    for kind, var, expr in events:
        locals_.append(kind + " " + var + ";")
        # A killed event source used only before parking is not a live reference.
        if kind != "unit" or var in live_events:
            data.append((kind, var))
    # A constructor may be the last lexical use of a local before Wait.
    from .compiler.pending_ui import bind_profile_label, pending_ui, profile_reads
    destinations={}
    handoffs = pending_ui(tree, code, declarations, scalars, destinations) if "LastCreated" in actions and "Dialog" in actions else {}
    required = {pc: info[2] for pc, info in handoffs.items()}
    profiles = profile_reads(tree, code, scalars) if "BankLastCreated" in actions else {}
    profile_label = bind_profile_label(tree, code, name, profiles, destinations)
    for pc, (_, player) in profiles.items():
        required[pc] = set(required.get(pc, ())) | {player}
    for kind, var, default in skip_fields:
        locals_.append(f"{kind} {var}={default};")
        data.append((kind, var))
        for pc in range(1, count+1):
            required[pc] = set(required.get(pc, ())) | {var}
    from .compiler.visual_waits import panel_plan
    panel = None if panel_replay else panel_plan(actions,audiences)
    if panel:
        for name in panel["audiences"]:
            if ("playergroup",name) not in data:
                data.append(("playergroup",name))
            for pc in range(1,count+1):
                required[pc] = set(required.get(pc, ())) | {name}
    if any("uwHandoffText" in names for names in required.values()):
        locals_.append('text uwHandoffText=StringToText("");')
        data.append(("text","uwHandoffText"))
    for field in scalars:
        if field not in data and any(field[1] in names for names in required.values()):
            data.append(field)
    counts = {}
    fields = []
    # A direct copy of EventPlayer is a slot, even when declared as an integer.
    # Do not remap counters that are subsequently overwritten or incremented.
    masked_actions = clean(actions)
    from .compiler.regions import local_shapes
    geometry = local_shapes(declarations, initial, actions, data, readers)
    for kind, var in data:
        if kind == "region":
            kind = geometry.get(var, kind)
        writes = re.findall(
            r"(?<!\.)\b" + re.escape(var) + r"\s*(?:=(?!=)|[+\-*/%]=|\+\+|--)",
            masked_actions,
        )
        if is_player_response(var) or (
            kind == "int"
            and len(writes) == 1
            and re.search(
                r"(?<!\.)\b" + re.escape(var) + r"\s*=\s*uwEventPlayer\s*;",
                masked_actions,
            )
        ):
            kind = "player"
        # A local array element and the parameter of its delayed updater
        # both refer to the current control instance, never its raw handle.
        if kind == "int" and var.partition("[")[0] in control_locals:
            kind = "control"
        if var == "uwEventDialogControl" or (
            kind == "int"
            and re.search(
                r"\b" + re.escape(var) + r"\s*=\s*uwEventDialogControl\s*;",
                clean(actions),
            )
        ):
            kind = "control"
        counts[kind] = counts.get(kind, 0) + 1
        fields.append((var, "uwData" + kind + str(counts[kind])))
    fields, counts, active_slots = shared_slots(fields, counts, actions, sleep_lines, count, required)
    lines = [
        f"// Resume {name} without replaying prior actions.",
        f"bool UMSW_Run{owner}() {{",
        "    int uwSlot;",
        "    int uwPc;",
        "    fixed uwDelay;",
    ]

    if marker_bound:
        lines.append("    bool uwMarkerResume=false;")
    if handoffs:
        lines.extend(["    int uwHandoffNew;", "    bool uwHandoffResume=false;"])
    if profile_label:
        lines.append("    bool uwProfileResume=false;")
    movies = list(special_sites(tree, {"film"}))
    joins = list(special_sites(tree, {"join"}))
    barriers = list(special_sites(tree, {"barrier"}))
    ai_steps = list(special_sites(tree, {"ai"}))
    audio_steps = list(special_sites(tree, {"audio"}))
    if movies and "UMSW_EndFilm(" in actions:
        lines += ["    int uwMovieId;"]
    if movies or barriers or audio_steps or list(special_sites(tree, {"dialogue"})):
        lines += ["    int uwGeneration;"]
    if re.search(r"TriggerExecute\([^\n]+,\s*true\);", clean(actions)):
        lines += ["    int uwEntry=uwEpoch;"]
    lines += ["    " + line for line in locals_]
    lines += ["    if (UMS_IsLoading() || UMSX_Held()) { return true; }"]
    lines += [
        f"    uwSlot=UMSW_Claim({owner});",
        "    if (uwSlot>0) {",
        *(["        uwMarkerResume=true;"] if marker_bound else []),
        *(["        uwProfileResume=true;"] if profile_label else []),
        "        uwPc=uwStep[uwSlot];",
        "        uwDelay=uwDeadline[uwSlot];",
        (
            "        if (uwReal[uwSlot]) { uwDeadline[uwSlot]=TimerGetElapsed(uwClock)+uwDelay; } else { uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay; }"
            if "c_timeReal" in clean(actions) or audio_steps
            else "        uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay;"
        ),
    ]
    lines += [f"        {v}={a}[uwSlot];" for v, a in fields]
    if skip_fields:
        from .templates import galaxy as skip_template
        lines.append("        " + skip_template("SkipResume").strip())
    lines += ["        " + item for item in reset]
    if group:
        lines.extend("        " + statement for statement in group["recipe"])
        lines.append("        if (uwPc>=2) { " + group["blend"] + " }")
        lines.append("        if (uwPc==3) { " + " ".join(group["fade"]) + " }")
        for path in group["dialogs"]:
            lines.append(f"        {dict(fields)[path]}[uwSlot]={path};")
    lines.extend("        "+line for line in actor_replay)
    lines.extend(replay_models(models,fields))
    if not panel_replay:
        from .compiler.visual_waits import panel_sequence
        panel_replay=panel_sequence(panel,dict(fields))
    lines.extend("        "+line for line in panel_replay)
    if image:
        lines += ["        " + line for line in image["recreate"]]
        lines.append("        uwDataimage1[uwSlot]="+image["id"]+";")
    if ai_steps:
        lines.append(
            "        if (uwAI[uwSlot]) { uwDeadline[uwSlot]=AIGetTime()+uwDelay; }"
        )
    if barriers:
        lines.append(
            "        if ("
            + " || ".join(f"uwPc=={step}" for step in barriers)
            + ") { uwDelay=0.0; }"
        )
    if joins:
        join_test = " || ".join("uwPc==" + str(step) for step in joins)
        lines.append(
            ("        else if (" if barriers else "        if (")
            + join_test
            + ") { if (!UMSW_Rejoin(uwSlot)) { return true; } }"
        )
    if movies:
        condition = " || ".join("uwPc==" + str(step) for step in movies)
        lines += [
            ("        else if (" if joins or barriers else "        if (")
            + condition
            + ") {",
            "            uwGeneration=uwEpoch;",
            "            if (UMS_FilmHandle(uwFilm[uwSlot])==c_cutsceneNone) { uwOwner[uwSlot]=0; uwOverflow+=1; return true; }",
            *[
                f"            if (uwPc=={step}) {{ {identifier}=UMS_FilmHandle(uwFilm[uwSlot]); }}"
                for step, identifier in rebound_movies(tree)
            ],
            "            WaitForCutsceneToEnd(UMS_FilmHandle(uwFilm[uwSlot]));",
            "            if (!UMSW_EndBlock(uwSlot,uwGeneration)) { return true; }",
            "        }",
            "        else if (!UMSW_Sleep(uwSlot,uwDelay)) { return true; }",
        ]
    else:
        lines += [
            ("        else " if joins or barriers else "        ")
            + "if (!UMSW_Sleep(uwSlot,uwDelay)) { return true; }"
        ]
    for pc, (key, player) in profiles.items():
        lines.append(f"        if (uwPc=={pc}) {{ BankLoad({key},{player}); }}")
    lines += ["    }", "    else {", "        uwPc=0;"]
    lines += ["        " + line for line in initial.splitlines() + timer_init]
    # Do this only on initial entry. A resumed worker has neither a live
    # bookmark event nor a usable raw cutscene ID.
    if film and "EventCutsceneBookmark" in body and re.search(
        rf"\bTriggerAddEventCutsceneBookmarkFired\(\s*{re.escape(name)}\s*,", clean(code)
    ):
        lines.append(
            f"        if (!UMS_FilmEvent({owner-1},EventCutsceneId(),EventCutsceneBookmark(),EventPlayer())) {{ return true; }}"
        )
    lines += [f"        {v}={expr};" for _, v, expr in events]
    live_units = {}
    if sleep_lines and (counts.get("unit") or models):
        by_line = {}
        try:
            live_after_wait(actions, by_line)
        except ValueError:
            # Unknown control flow must retain all original reference checks.
            pass
        else:
            live_units = {pc: by_line[line] for pc, line in sleep_lines.items() if line in by_line}
    from .analysis.liveness import refine_unit_cells
    for pc, live in live_units.items():
        live.update(required.get(pc, ()))
    refine_unit_cells(actions, fields, sleep_lines, live_units, required)
    for live in live_units.values():
        for item in borrowed:
            if item["name"] in live:
                live.add(item["unit"])
    if staging is not None:
        staging.pop(owner,None)
        if handoffs:
            from .compiler.pending_ui import stage_handoffs
            staging[owner]=stage_handoffs(handoffs,fields)
            handoffs={pc:(data[0],None) for pc,data in handoffs.items()}
    stores = FrameStores(owner,counts,count)
    lines = stores.helpers + lines
    lines += (
        ["    }"] + render_waits(tree, owner, name, active_slots or fields, live_units=live_units, stores=stores, handoffs=handoffs) + ["    return true;", "}"]
    )
    from .frontend.recovery_ast import verify_worker
    worker = "\n".join(lines)
    if image and image.get("registered"):
        from .frontend.calls import calls as image_calls
        for c in reversed(list(image_calls(worker))):
            if c.name=="DialogControlLastCreated":
                worker=worker[:c.start]+"UMSL47_"+worker[c.start:]
    if len(worker.encode("utf8"))>MAX_WORKER_BYTES:
        # Keep declaration/restore indentation used by the entry bridge.
        worker = "\n".join(s if len(s)-len(s.lstrip())<=8 else s.lstrip() for s in worker.split("\n"))
    verify_worker(worker)
    if staged_bindings is not None and staging is not None:
        edges = tuple(destinations.values())
        if profile_label:
            edges += ((profile_label, "profile"),)
        staged_bindings[owner]=(name,edges)
        if destinations and hasattr(staged_bindings, "record"):
            staged_bindings.record(owner, destinations, fields)
    if control_slots is not None:
        for variable, cell in fields:
            if variable.partition("[")[0] in control_locals:
                if not cell.startswith("uwDatacontrol"):
                    raise ValueError(f"Unresolved frame control {variable}")
                control_slots.append((owner, variable, cell))
    return worker, count, counts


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


def delayed_library_entries(root, code, next_owner, readers=()):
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
            worker, num, counts = wait_worker(f"uwMap[{owner}]", text, owner, readers=readers)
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


def helper_entries(root, code, helpers, next_owner):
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
            worker, num, counts = wait_worker("TriggerGetCurrent()", flat, owner, readers=helpers.region_readers)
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


def expand_waits(root, code, cinema=False, local_code="", local_files=None, regions=(), doodads=(), worker_triggers=None, startup_regions=(), markers=(), staged_bindings=None, library_loops=None, control_locals=None):
    """Replace supported trigger actions only in the generated components copy."""
    staging={}
    def bound_worker(*args,**kwargs):
        result=wait_worker(*args, readers=helpers.region_readers, markers=markers, staging=staging, staged_bindings=staged_bindings, **kwargs)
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
    code, library = delayed_library_entries(root, code, len(names) + 1, helpers.region_readers)
    code, standalone = helper_entries(
        root, code, helpers, len(names) + len(library) + 1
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
            worker, num, counts = bound_worker(name, expanded, owner, code, cinema)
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
        for shape in ("localcircle", "localrect"):
            if shape in widths:
                report.append(f"PortableRegion\t{owner}\t{name}\t{widths[shape]} {shape} slots by realized geometry")
        if "region" in widths:
            report.append(f"RegionFrame\t{owner}\t{name}\t{len(regions)} placed IDs, dynamic identities require the original match (4096 distinct regions), shape edits not rewound")
    independent_clock = any("GameSetMissionTimePaused" in src and
                            any(t.text=="GameSetMissionTimePaused" for t in tokens(src))
                            for src in (code,local_code) if src)
    runtime = frame_io(workers, skipped, unsafe, install_lazy(install,mirrors,custom,private),
                       refresh, observed, regions, independent_clock,doodads,startup_regions,staging,live_controls)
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
