"""Compile one handler to a resumable worker. Map-wide dispatch lives in waits."""
import re

from ..analysis.call_graph import TRANSMISSIONS, wait_calls
from ..analysis.liveness import live_after_wait
from ..films import instrument
from ..parser.statements import canonical, parse
from ..source import PATH, clean, fields
from .continuations import wait_tree, rebound_movies, special_sites, render_waits
from .custom import action_locals
from .entry import entry_values, event_values, is_player_response
from .locals import FrameStores, shared_slots, wait_locals
from .parked import IDLE, constant_extents, idle_calls, private_timers
from .sound import sound_references, sound_waits
from .visual_waits import pin_scroll_controls

MAX_WORKER_BYTES = 256 * 1024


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


def wait_worker(name, body, owner, code="", film=False, *, readers=(), shape_inputs=None, markers=(), timed_markers=(), staging=None, staged_bindings=None, control_locals=(), control_slots=None, overlays=None, frame_controls=None, inferred_slots=None, screen_plans=None):
    """Build a trigger worker without reevaluating original GUI conditions."""
    if "// Actions" not in body:
        raise ValueError("blocking call or custom prologue")
    pre, actions = body.split("// Actions", 1)
    guard = re.match(r"\s*if\s*\(!runActions\)\s*\{\s*return true;\s*\}", actions)
    if not guard:
        raise ValueError("custom action guard")
    from .timer_wait import lower_timer_waits

    from .marker_wait import marker_resume
    actions, marker_bound = marker_resume(actions[guard.end():],() if "uwMarkerResume" in pre else markers, timed_markers)
    series = marker_bound and "uwMarkerSerial" in actions and bool(timed_markers)
    marker_bound = marker_bound and not series
    from .screen_wait import bind as bind_screen_wait
    actions, screen_bound = bind_screen_wait(actions, code, screen_plans, owner)
    actions, _ = lower_timer_waits(actions, code)
    from .parked_parent import pin as pin_shared_parent
    actions, shared_parent = pin_shared_parent(actions, code, owner)
    inline, actions = action_locals("\n".join(canonical(parse(actions))))
    from .loop_cursor import player_loops
    actions = sound_waits(player_loops(actions, inline, body))
    actions, parked = idle_calls(actions, body)
    from .loop_cursor import pin_bounds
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
    from .entry import entry_only_timer
    direct_timer = entry_only_timer(actions)
    if "EventTimer(" in actions and not direct_timer:
        actions, timer_init = timer_context(actions, code)
    if film:
        from ..films import dialog_waits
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
    overlay = None
    if overlays is not None:
        from .overlay import lower_overlay
        actions, declarations, overlay = lower_overlay(actions, declarations, owner, code, initial)
    timers = private_timers(declarations, initial, actions)
    rectangles = set()
    initial = entry_values(name, owner, declarations, initial, actions, timers, rectangles)
    actions, events = event_values(actions, direct_timer)
    from .parked import bank_aliases
    actions = bank_aliases(actions,declarations,code)
    actions, declarations = pin_scroll_controls(actions, declarations)
    from .visual_waits import pin_portrait_controls, transient_panel
    actions, panel_replay = transient_panel(actions,body,parked)
    actions, declarations = pin_portrait_controls(actions, declarations)
    from .models import model_plans, model_locals, replay_models
    actions, models = model_plans(actions,declarations+"\n"+"\n".join(inline))
    from .models import borrowed_actors, cleanup_model
    actions = cleanup_model(actions, models)
    from .lifetimes import lifetime_models
    actions = lifetime_models(actions,models)
    actions, borrowed, actor_replay = borrowed_actors(actions, declarations+"\n"+"\n".join(inline))
    sound_flags=[]
    actions, sounds = sound_references(actions,declarations+"\n"+"\n".join(inline),sound_flags)
    from .unit_register import pin_unit
    actions, declarations = pin_unit(actions, declarations, code)
    from .skip_scope import skip_scope
    actions, skip_fields = skip_scope(actions, declarations + initial + code)
    from .motion import motion_plan, motion_locals
    motion = motion_plan(actions, declarations, code)
    if motion:
        actions = "\n".join(motion["code"])
    sleep_lines = {}
    bank_lines = {}
    tree, count = wait_tree(actions, sleep_lines, bank_lines)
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
    from ..frontend.recovery_ast import dialog_group
    group = dialog_group(declarations, actions) if count == 3 else None
    scalars = []
    audiences = []
    locals_, data = wait_locals(declarations, initial + "\n" + actions, reset, models, timers, sounds,
                                group["owner"] if group else None, {a["name"] for a in borrowed}, scalars, audiences)
    if series:
        locals_.extend(["int uwMarkerSerial=0;", "int uwMarkerRef;"])
        data.append(("int","uwMarkerSerial"))
    if motion:
        motion_locals(motion, locals_, data)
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
    from ..frontend.recovery_ast import image_plan
    image = image_plan(locals_, actions)
    if image and re.search(r"\b(?:UMSL47_)?DialogDestroy(?:All\s*\(|\s*\(\s*"+re.escape(image["parent"])+r"\b)", clean(code)):
        from ..frontend.recovery_ast import parent_recipe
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
    from .pending_ui import bind_profile_label, pending_ui, profile_reads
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
    from .visual_waits import bind_sequence_parent, panel_plan
    panel = None if panel_replay else panel_plan(actions,audiences)
    if panel:
        from .visual_waits import bind_sequence_locals
        bind_sequence_locals(panel, data, tree)
        bind_sequence_parent(panel, tree, locals_, body)
        for name in panel["audiences"]:
            if ("playergroup",name) not in data:
                data.append(("playergroup",name))
            for pc in range(1,count+1):
                required[pc] = set(required.get(pc, ())) | {name}
    if any("uwHandoffText" in names for names in required.values()):
        locals_.append('text uwHandoffText=StringToText("");')
        data.append(("text","uwHandoffText"))
    for field in scalars:
        if panel and field[1] in panel.get("frameItems", ()):
            continue
        if field not in data and any(field[1] in names for names in required.values()):
            data.append(field)
    counts = {}
    fields = []
    # A direct copy of EventPlayer is a slot, even when declared as an integer.
    # Do not remap counters that are subsequently overwritten or incremented.
    masked_actions = clean(actions)
    from .regions import local_shapes
    geometry = local_shapes(declarations, initial, actions, data, readers, shape_inputs)
    frame_handles = {}
    if frame_controls:
        eligible = {var for kind, var in data if kind == "int" and var.isidentifier()
                    and var not in initial and var not in control_locals}
        frame_handles = frame_controls.classify(actions, eligible, declarations)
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
        if kind == "int" and (var.partition("[")[0] in control_locals or var in frame_handles):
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

    if shared_parent:
        lines.append("    int uwHost50=0;")
    if screen_bound:
        lines.append("    bool uwScreenResume=false;")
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
        *(["        uwScreenResume=true;"] if screen_bound else []),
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
    if "UMSL48_OwnsChild(" in actions:
        from ..analysis.variant_panels import resume_flags
        lines.extend(f"        {flag}=true;" for flag in resume_flags(locals_, actions))
    if shared_parent:
        lines.extend([f"        uwHost50=UMSW50_Parent{owner}();",
                      '        if (uwHost50<=0) { uwOwner[uwSlot]=0; DataTableSetString(true,"UMS.VerifyError","Missing shared dialog"); return true; }'])
    if skip_fields:
        from ..templates import galaxy as skip_template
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
    if motion:
        lines.extend("        "+stmt for stmt in motion["replay"])
        lines.append("        uwDatamotion1[uwSlot]=uwMotion48Panel;")
        lines.append("        uwDatamotionepoch1[uwSlot]=uwMotion48Generation;")
    if not panel_replay:
        from .visual_waits import panel_sequence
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
    from ..analysis.liveness import refine_unit_cells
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
            from .pending_ui import stage_handoffs
            staging[owner]=stage_handoffs(handoffs,fields,body)
            handoffs={pc:(data[0],None) for pc,data in handoffs.items()}
    if frame_handles and not active_slots:
        from ..analysis.frame_controls import control_stores
        active_slots = control_stores(fields, frame_handles, actions, count, sleep_lines | bank_lines)
    stores = FrameStores(owner,counts,count)
    lines = stores.helpers + lines
    lines += (
        ["    }"] + render_waits(tree, owner, name, active_slots or fields, live_units=live_units, stores=stores, handoffs=handoffs, claims=(panel or {}).get("claimedItems", ())) + ["    return true;", "}"]
    )
    from ..frontend.recovery_ast import verify_worker
    worker = (shared_parent if shared_parent else "") + "\n".join(lines)
    if image and image.get("registered"):
        from ..frontend.calls import calls as image_calls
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
            staged_bindings.record(owner, destinations, fields, staging.get(owner, ()))
    if control_slots is not None:
        for variable, cell in fields:
            if variable.partition("[")[0] in control_locals:
                if not cell.startswith("uwDatacontrol"):
                    raise ValueError(f"Unresolved frame control {variable}")
                control_slots.append((owner, variable, cell))
    if overlay:
        from .overlay import bind_overlay
        worker = bind_overlay(worker, owner, fields, overlay, overlays)
    if inferred_slots is not None:
        inferred_slots[owner] = [(variable, cell, frame_handles[variable])
                                 for variable, cell in fields if variable in frame_handles]
        if hasattr(inferred_slots, "record_steps"):
            inferred_slots.record_steps(owner, active_slots, count)
    return worker, count, counts
