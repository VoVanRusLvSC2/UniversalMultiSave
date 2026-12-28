"""Track map-owned visual state and protect trigger entry points."""

import hashlib
from functools import lru_cache
from .frontend.recovery_ast import _vm
import re
import xml.etree.ElementTree as ET

from .rewind import rewrite_placed_xml
from .source import PATH, arguments, block, clean, gui_order, trigger_nodes


def binding_key(path, kind):
    """Match the stable keys used by the typed field adapter."""
    return "A" + hashlib.sha256((path + kind).encode()).hexdigest()[:16]


@lru_cache(maxsize=1)
def _replay_checker():
    return _vm().get("umsReplayOperand")


@lru_cache(maxsize=4096)
def _closed_operands(body):
    return _replay_checker()(body)


def presentation_token(fn, args):
    """Select replayable, constant visual commands. Never execute strings from the bank."""
    body = ",".join(args)
    masked = clean(body)
    if re.search(r"\b(?:gv_|lv_|auto|gf_|Event|Random|Trigger|UMS_|uw[A-Z])\w*", masked):
        return None
    if set(re.findall(r"\b(\w+)\s*\(", masked)) - {
        "RegionEntireMap",
        "RegionFromId",
        "ActorFromDoodad",
        "DoodadFromId",
        "PlayerGroupAll",
        "PlayerGroupSingle",
        "Color",
        "ColorWithAlpha",
        "StringExternal",
        "StringToText",
        "ActorScopeFromActor",
        "ActorScopeFromUnit",
        "UnitFromId",
    }:
        return None
    if not _closed_operands(body):
        return None
    if fn == "TerrainShowRegion" and len(args) == 2:
        return "terrain:" + args[0]
    if fn == "RegionPlayableMapSet" and len(args) == 1:
        return "playable"
    if fn in ("PlayerSetBounds", "CameraSetBounds") and len(args) >= 2:
        return fn + ":" + args[0]
    if fn == "libNtve_gf_ShowHideDoodadsInRegion":
        return "visibility:" + ",".join(args[1:])
    if fn == "libNtve_gf_PlayAnimationOnDoodadsInRegion":
        return "anim:" + ",".join(args[:3])
    if fn == "libNtve_gf_ClearAnimationOnDoodadsInRegion":
        return "anim:" + ",".join(args[:3])
    if fn in ("libNtve_gf_SetAnimationTime", "libNtve_gf_SetAnimationTimeScale",
              "libNtve_gf_SetAnimationDuration", "libNtve_gf_SetAnimationCompletion") and "ActorFromDoodad(" in body:
        return fn + ":" + ",".join(args[:2])
    if fn in ("libNtve_gf_PlayAnimation", "libNtve_gf_ClearAnimation") and "ActorFromDoodad(" in body:
        return "anim:" + ",".join(args[:2])
    if fn in ("ActorSend", "libVCMI_gf_SendActorMessageToDoodadsInRegion"):
        index = 1 if fn == "ActorSend" else 0
        if index and "ActorFromDoodad(" not in body:
            return None
        message = re.match(
            r'"(SetScale|SetTintColor|SetOpacity|SetPosition|SetRotation|SetFacing|SetTimeScale|SetModel|SetVisibility|ModelSwap|AnimPlay|AnimSetTimeScale|AnimSetTime|SetHeight|SetOpacityTime)\b',
            args[index],
        )
        if message:
            return message[1] + ":" + ",".join(args[:index] + args[index + 1 :])
    if fn in (
        "GameSetLighting",
        "EnvironmentShow",
        "FogSetDensity",
        "UISetWorldVisible",
        "UISetCursorVisible",
        "CinematicFade",
        "CutsceneFade",
        "UISetUIVisible",
    ):
        audience = next((x for x in args if "PlayerGroup" in x), "")
        return fn + ":" + audience
    return None


def placed_actions(body):
    """Resolve literal placements in code while preserving quoted text and comments."""
    # Resolve editor placements inside executable actions, including resumed workers.
    # Masked spans keep quoted script samples and comments byte-for-byte intact.
    spans = list(re.finditer(r"\bUnitFromId(?=\(\d+\))", clean(body)))
    for m in reversed(spans):
        body = body[: m.start()] + "UMS_Placed" + body[m.end() :]
    return body


def _placed_replay(fn, values, doodads, recipes, pad):
    """Match a bare handle once at execution. Only literal placements enter the callback."""
    if not values or not doodads:
        return ""
    handle = re.fullmatch(r"ActorFromDoodad\s*\(\s*([a-zA-Z_]\w*)\s*\)", values[0])
    if not handle:
        return ""
    out = []
    for identity in sorted(set(doodads)):
        if type(identity) is not int or not 0 < identity <= 2147483647:
            continue
        placed = f"DoodadFromId({identity})"
        args = [f"ActorFromDoodad({placed})", *values[1:]]
        key = presentation_token(fn, args)
        if key is None:
            return ""
        replay = fn + "(" + ", ".join(args) + ");"
        token = hashlib.sha256(replay.encode()).hexdigest()[:16]
        recipes[token] = replay
        prop = hashlib.sha256(key.encode()).hexdigest()[:16]
        out.append(f'{pad}if ({handle[1]}!=null && {handle[1]}=={placed}) {{ UMSX_Observe("{prop}","{token}"); }}\n')
    return "".join(out)


def _action_chunks(body):
    """Keep source gaps verbatim and isolate each direct action from its neighbors."""
    from .frontend.recovery_ast import action_statements

    chunks, actions = [], {}
    previous = 0
    line_end = re.compile(r"[ \t]*\r?\n")
    for start, end, name in action_statements(body):
        if not previous <= start < end <= len(body):
            raise ValueError("Invalid visual statement span")
        # Keep the original line ending with a standalone action. The GUI
        # comparison removes inserted observations and expects exact trivia.
        gap = body[previous:start]
        pad = gap.rsplit("\n", 1)[-1]
        if pad.strip():
            pad = ""
        if len(gap) > len(pad):
            chunks.append(gap[:len(gap)-len(pad)])
        statement = body[start:end]
        if name:
            # The AST already bounds the call. Do not join arguments across
            # semicolons in strings, comments or adjacent assignments.
            masked = clean(statement)
            args = masked.find("(", len(name))
            close = masked.rfind(")")
            if not (0 <= args < close and statement.startswith(name)):
                raise ValueError(f"Invalid visual call span for {name}")
            actions[len(chunks)] = (pad, name, statement[args+1:close])
        newline = line_end.match(body, end)
        previous = newline.end() if newline else end
        chunks.append(pad + body[start:previous])
    chunks.append(body[previous:])
    return chunks, actions


def observe_actions(body, recipes, counts, actors, vision=False, doodads=()):
    """Decorate only top-level statements. Keep argument expressions single-evaluation."""
    body = placed_actions(body)
    # Keep continuation recipes on the original journal functions. Replace
    # only Recovery callee tokens, including in multiline GUI fragments.
    from .analysis.actions import observer_sites
    journal = {
        "DialogControlAddItem":"UMSX_AddItem",
        "DialogControlRemoveItem":"UMSX_RemoveItem",
        "DialogControlRemoveAllItems":"UMSX_RemoveAllItems",
        "DialogControlFadeTransparency":"UMSX_Fade",
        "TimerStart":"UMSX_Start",
        "TimerRestart":"UMSX_Restart",
    }
    parts=[]
    last=0
    for start,end,name in observer_sites(body,targets=journal):
        parts.extend((body[last:start],journal[name]))
        counts[name]=counts.get(name,0)+1
        last=end
    if parts:
        body="".join(parts)+body[last:]
    lines, actions = _action_chunks(body)
    for i, (pad, fn, raw) in actions.items():
        line = lines[i]
        if fn in ("libNtve_gf_CreateActorAtPoint", "ActorCreate") and i + 1 < len(lines):
            # Require both a stable actor variable and a reconstructible template.
            slot = re.fullmatch(
                r"\s*(gv_\w+(?:\.\w+|\[\d+\])*)\s*=\s*(?:libNtve_gf_)?ActorLastCreated\(\);\s*",
                lines[i + 1],
            )
            static = re.fullmatch(r'"[a-zA-Z0-9_]+",\s*PointFromId\(\d+\)', raw)
            scoped = re.fullmatch(
                r'ActorScopeFromActor\(ActorFromDoodad\(DoodadFromId\(\d+\)\)\),\s*"\w+",\s*null,\s*null,\s*null',
                raw,
            )
            if slot and (static or scoped):
                field = slot[1]
                prop = hashlib.sha256(("actor:" + field).encode()).hexdigest()[:16]
                token = hashlib.sha256((field + line.strip()).encode()).hexdigest()[:16]
                actors[field] = prop
                lines[i + 1] = (
                    lines[i + 1].rstrip() + "\n" + pad + f'UMSX_Observe("{prop}","{token}");\n'
                )
                recipes[token] = line.strip() + " " + slot[0].strip()
                counts["ActorTemplate"] = counts.get("ActorTemplate", 0) + 1
                continue
        if fn == "ActorSend" and raw.endswith('"Destroy"'):
            field = raw.split(",")[0].strip()
            if re.fullmatch(r"gv_\w+(?:\.\w+|\[\d+\])*", field):
                prop = hashlib.sha256(("actor:" + field).encode()).hexdigest()[:16]
                lines[i] = (
                    pad
                    + f'if ({field}!=null) {{ ActorSend({field},"Destroy"); {field}=null; }}\n'
                    + pad
                    + f'UMSX_Observe("{prop}","absent");\n'
                )
                counts["ActorRetire"] = counts.get("ActorRetire", 0) + 1
                continue
        if vision and fn=="VisRevealerDestroy":
            lines[i] = line.replace("VisRevealerDestroy(", "UMSR_DropVision(", 1)
            counts[fn] = counts.get(fn, 0) + 1
            continue
        if (fn in ("ObjectiveDestroy", "PingDestroy") and re.fullmatch(
            r"gv_\w+(?:\.\w+|\[\d+\])*", raw
        )) or (fn=="PingDestroy" and re.fullmatch(
            r"gv_\w+\[(?:EventPlayer\(\)|PlayerGroupLoopCurrentDeprecated\(\)|UnitGetOwner\(EventUnit(?:TargetUnit)?\(\)\))\]",raw
        )):
            # A destroyed handle may stay positive in Galaxy. Clear it at its owner.
            lines[i] = pad + f"if ({raw}>0) {{ {fn}({raw}); {raw}=0; }}\n"
            counts[fn] = counts.get(fn, 0) + 1
            continue
        if fn in ("PlayerSetBounds", "CameraSetBounds"):
            args = arguments(raw)
            if len(args) == (2 if fn == "PlayerSetBounds" else 3):
                player = re.fullmatch(r"(?:PlayerGroupSingle\()?(auto\w+_var|uwEventPlayer)\)?", args[0])
                if (
                    player
                    and re.fullmatch(r"(?:RegionFromId\(\d+\)|RegionEntireMap\(\))", args[1])
                    and (len(args) == 2 or args[2] in ("true", "false"))
                ):
                    # Record the player at execution, not the loop cursor at load time.
                    for slot in range(1, 16):
                        call = line.strip().replace(player[1], str(slot))
                        token = hashlib.sha256(call.encode()).hexdigest()[:16]
                        prop = hashlib.sha256(
                            (fn + ":" + args[0].replace(player[1], str(slot))).encode()
                        ).hexdigest()[:16]
                        recipes[token] = call
                        lines[i] += (
                            pad
                            + f'if ({player[1]}=={slot}) {{ UMSX_Observe("{prop}","{token}"); }}\n'
                        )
                    counts[fn] = counts.get(fn, 0) + 1
                    continue
        if fn == "TimerWindowDestroy" and re.fullmatch(PATH, raw):
            lines[i] = pad + f"if ({raw}>0) {{ TimerWindowDestroy({raw}); {raw}=0; }}\n"
            counts[fn] = counts.get(fn, 0) + 1
            continue
        if fn.startswith(
            (
                "libNtve_gf_",
                "libVCMI_gf_",
                "Actor",
                "GameSetLighting",
                "EnvironmentShow",
                "FogSetDensity",
                "UISet",
                "CinematicFade",
                "CutsceneFade",
                "TerrainShowRegion",
                "RegionPlayableMapSet",
                "CameraSetBounds",
                "PlayerSetBounds",
            )
        ):
            values = arguments(raw)
            placed = _placed_replay(fn, values, doodads, recipes, pad)
            if placed:
                lines[i] = line.rstrip() + "\n" + placed
                counts[fn] = counts.get(fn, 0) + 1
                continue
            key = presentation_token(fn, values)
            if key is not None:
                token = hashlib.sha256(line.strip().encode()).hexdigest()[:16]
                prop = hashlib.sha256(key.encode()).hexdigest()[:16]
                replay = line.strip()
                # Seeking to the target state must never introduce a blocking fade.
                if fn in ("CinematicFade", "CutsceneFade"):
                    values = arguments(raw)
                    values[1] = "0.0"
                    values[-1] = "false"
                    replay = fn + "(" + ",".join(values) + ");"
                recipes[token] = replay
                lines[i] = line.rstrip() + "\n" + pad + f'UMSX_Observe("{prop}","{token}");\n'
                counts[fn] = counts.get(fn, 0) + 1
    return observed_calls("".join(lines))


def gate_events(root, code, library=""):
    """Fence event actions in both the editor tree and its matching source export."""
    prefix=re.escape("lib"+library+"_") if library else ""
    names = re.findall(r"^trigger\s+("+prefix+r"gt_\w+)\s*;",clean(code),re.MULTILINE)
    if library and len(names)!=len(gui_order(root)):
        raise ValueError(f"Unmatched GUI trigger declaration order in library {library}")
    nodes = trigger_nodes(names, root, "lib"+library+"_" if library else "")
    used = {e.get("Id") for e in root.findall("Element")}
    changes = []
    for index, m in enumerate(
        re.finditer(
            r"^bool ("+prefix+r"gt_\w+)_Func\s*\(bool testConds,\s*bool runActions\)\s*\{(.*?)^\}",
            code,
            re.MULTILINE | re.DOTALL,
        )
    ):
        node = nodes.get(m[1])
        if node is None or node.find("Action") is None:
            continue
        if "LoadUMS(" in m[2] or "UMSW_Run" in m[2] or "UMS_On" in m[2]:
            continue
        mark = re.search(r"// Actions\s*if\s*\(!runActions\)\s*\{\s*return true;\s*\}", m[2])
        if not mark:
            continue
        uid = f"{0xAB250000 + index:08X}"
        if uid in used:
            raise ValueError("Pause action ID collision")
        check = "if (UMSX_Held()) { return true; }"
        node.insert(
            list(node).index(node.find("Action")), ET.Element("Action", Type="FunctionCall", Id=uid, **({"Library":library} if library else {}))
        )
        action = ET.SubElement(root, "Element", Type="FunctionCall", Id=uid)
        ET.SubElement(action, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
        ET.SubElement(action, "ScriptCode").text = block(check)
        changes.append(m.start(2) + mark.end())
    for offset in reversed(changes):
        code = code[:offset] + "\n    " + check + code[offset:]
    total=len(changes)
    if not library:
        for lib in root.findall("Library"):
            ident=lib.get("Id")
            if ident and ident!="A55E0401" and lib.find("Root") is not None:
                code,count=gate_events(lib,code,ident)
                total+=count
    return code,total


def bind_caption_leaves(root, node, actions, after):
    """Patch individual GUI leaves so native campaign references survive export."""
    if "lib" not in actions or len(actions.splitlines()) != len(after.splitlines()):
        return False
    kinds = {
        "TransmissionSendForPlayerSelect": ("00B542C6", "UMSX_TransmissionSendForPlayerSelect"),
        "UnitGroupIssueOrder": ("00000108", "UMSX_GroupOrderAtUnit"),
        "TriggerStop": ("698FE891", "UMSX_TriggerStop"),
        "TriggerDestroy": ("F97DA2B8", "UMSX_TriggerDestroy"),
    }
    pending = {}
    for before, changed in zip(actions.splitlines(), after.splitlines()):
        if before == changed:
            continue
        match = re.fullmatch(r"    (\w+)\(.*\);", before)
        if not match or match[1] not in kinds:
            return False
        key, wrapper = kinds[match[1]]
        if not changed.startswith("    " + wrapper + "(") or not changed.endswith(");"):
            return False
        pending.setdefault(key, []).append(changed.strip())
    if not pending:
        return False
    calls, lines = [], []
    for key, edits in pending.items():
        targets = []
        for ref in node.findall("Action[@Type='FunctionCall']"):
            uid = ref.get("Id")
            call = root.find(f"Element[@Type='FunctionCall'][@Id='{uid}']")
            if call is None or call.find(f"FunctionDef[@Library='Ntve'][@Id='{key}']") is None:
                continue
            if len(root.findall(f"Element/Action[@Id='{uid}']")) != 1:
                return False
            targets.append(call)
        if len(targets) != len(edits):
            return False
        if key == "00B542C6":
            for call, line in zip(targets, edits):
                ids = set(re.findall(r'StringExternal\("Param/Value/(\w+)"\)', line))
                if not ids or not ids.issubset({p.get("Id") for p in call.findall("Parameter")}):
                    return False
        calls.extend(targets)
        lines.extend(edits)
    for call, line in zip(calls, lines):
        for child in list(call):
            call.remove(child)
        ET.SubElement(call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
        ET.SubElement(call, "ScriptCode").text = block(line)
    return True


def visual_bindings(root, code, runtime, cinema, vision=False, doodads=()):
    """Preserve GUI event definitions and conditions. Touch only selected actions in the copy."""
    recipes = {}
    actors = {}
    counts = {}
    report = []
    runtime = observe_actions(runtime, recipes, counts, actors, vision, doodads)
    listeners = re.findall(
        r"(?m)^\s*TriggerAddEventCutsceneBookmarkFired\(\s*(gt_\w+)\s*,", clean(code)
    )
    names = re.findall(r"^trigger\s+(gt_\w+)\s*;", clean(code), re.MULTILINE)
    nodes = trigger_nodes(names, root)
    patches = []
    extra = []
    used = {e.get("Id") for e in root.findall("Element")}
    for index, m in enumerate(
        re.finditer(
            r"^bool (gt_\w+)_Func\s*\(bool testConds,\s*bool runActions\)\s*\{(.*?)^\}",
            code,
            re.MULTILINE | re.DOTALL,
        )
    ):
        name, body = m.groups()
        if name not in nodes or "// Actions" not in body:
            continue
        pre, actions = body.split("// Actions", 1)
        guard = re.match(r"\s*if\s*\(!runActions\)\s*\{\s*return true;\s*\}", actions)
        if not guard or "UMSW_Run" in actions or "libA55E0401_gf_LoadUMS(" in actions:
            continue
        actions = actions[guard.end() :]
        # Never duplicate a local initializer with effects or lose a lexical event context.
        prefix = pre.split("// Conditions")[0]
        if re.search(r"=\s*\w+\s*\(", clean(prefix)) or "Wait(" in clean(actions):
            continue
        after = observe_actions(actions, recipes, counts, actors, vision, doodads)
        if name in listeners and cinema:
            after = (
                "\n    if (!UMS_FilmEvent("
                + str(index)
                + ",EventCutsceneId(),EventCutsceneBookmark(),EventPlayer())) { return true; }\n"
                + after
            )
            report.append(f"BookmarkGuard\t{listeners.count(name)}\t{name}")
        if after == actions:
            continue
        uid = f"{0xAB230000 + index:08X}"
        if uid in used:
            raise ValueError("Observation action ID collision")
        worker = "UMSX_Action" + str(index)
        node = nodes[name]
        # Campaign includes come from GUI references. Preserve those nodes when
        # only their unit arguments or top-level transmissions need a binding.
        original = actions
        if re.search(r"\blib\w+_gf_", clean(actions)):
            actions = placed_actions(actions)
            if actions != original:
                rewrite_placed_xml(root, node.findall("Action"))
        if after == actions or bind_caption_leaves(root, node, actions, after):
            patches.append((m.end(2) - len(original), m.end(2), after))
            continue
        # The editor discovers external library includes through native GUI actions.
        # Keep a straight-line block intact when we only need to record its visual writes.
        # Never move observations past a branch, a suspended action or an early return.
        observed = re.findall(r'(?m)^    UMSX_Observe\("[0-9a-f]{16}","[0-9a-f]{16}"\);\n', after)
        plain = re.sub(r'(?m)^    UMSX_Observe\("[0-9a-f]{16}","[0-9a-f]{16}"\);\n', "", after)
        tail = re.search(r"(?m)^    return true;\s*\Z", actions)
        # Preserve native dependency discovery when a straight-line block also
        # contains catalog writes. Replace only matching, unshared action nodes.
        if observed and plain != actions and tail and plain == observed_calls(actions):
            raw = [line.strip() for line in actions[: tail.start()].splitlines() if line.strip()]
            gui = node.findall("Action")
            if len(raw) == len(gui) and all(re.fullmatch(r"\w+\(.*\);", line) for line in raw):
                edits = [
                    (item.get("Id"), observed_calls(line))
                    for item, line in zip(gui, raw)
                    if observed_calls(line) != line
                ]
                if all(
                    len(root.findall(f"Element/Action[@Id='{idx}']")) == 1
                    and root.find(
                        f"Element[@Type='FunctionCall'][@Id='{idx}']/FunctionDef[@Library='Ntve']"
                    )
                    is not None
                    for idx, _ in edits
                ):
                    for idx, line in edits:
                        action = root.find(f"Element[@Type='FunctionCall'][@Id='{idx}']")
                        for child in list(action):
                            action.remove(child)
                        ET.SubElement(
                            action, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123"
                        )
                        ET.SubElement(action, "ScriptCode").text = block(line)
                    plain = actions
        if (
            observed
            and plain == actions
            and tail
            and not re.search(
                r"[{}]|\b(?:return|if|else|while|for|switch|break|continue|Wait\w*|TriggerExecute)\b",
                clean(actions[: tail.start()]),
            )
        ):
            record = "".join(observed)
            ET.SubElement(node, "Action", Type="FunctionCall", Id=uid)
            call = ET.SubElement(root, "Element", Type="FunctionCall", Id=uid)
            ET.SubElement(call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
            ET.SubElement(call, "ScriptCode").text = block(record.strip())
            merged = actions[: tail.start()] + record + actions[tail.start() :]
            patches.append((m.end(2) - len(original), m.end(2), merged))
            continue
        for act in node.findall("Action"):
            node.remove(act)
        ET.SubElement(node, "Action", Type="FunctionCall", Id=uid)
        call = ET.SubElement(root, "Element", Type="FunctionCall", Id=uid)
        ET.SubElement(call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
        ET.SubElement(call, "ScriptCode").text = block(worker + "();")
        extra.append(
            "// Observe reversible presentation changes in this map handler.\nbool "
            + worker
            + "() {"
            + prefix
            + after
            + "}"
        )
        patches.append(
            (
                m.start(2) + body.index("// Actions"),
                m.end(2),
                "// Actions\n    if (!runActions) { return true; }\n    "
                + worker
                + "();\n    return true;\n",
            )
        )
    for start, end, patch in reversed(patches):
        code = code[:start] + patch + code[end:]
    for name, count in sorted(counts.items()):
        report.append(f"Observed\t{count}\t{name}")
    repaint = [
        "// Replay only constant visual operations generated for this map.",
        "bool UMSX_Repaint(bool testConds,bool runActions) {",
        "    int i=0;",
        "    int n;",
        "    string key;",
        "    bool matched;",
        "    if (!runActions) { return true; }",
        "    UMSX_LoadCoverage();",
        "    n=UMSX_LoadPresentation();",
        "    while (i<n) {",
        "        key=UMSX_Read(i);",
        "        matched=false;",
    ]
    for field in sorted(actors):
        repaint.insert(
            7, f'    if ({field}!=null) {{ ActorSend({field},"Destroy"); {field}=null; }}'
        )
    repaint.append('        if (key=="absent") { matched=true; }')
    for token, line in recipes.items():
        repaint.append(f'        if (key=="{token}") {{ {line} matched=true; }}')
    repaint += ["        UMSX_Result(matched);", "        i+=1;", "    }", "    return true;", "}"]
    # Restore the map mask after fog and camera work, while all original handlers are fenced.
    final = [
        "// Reassert the recorded stage after the engine updates vision and the minimap.",
        "void UMSR_Stage() {",
        "    int i=0;",
        "    string key=UMSX_Read(0);",
        '    while (i<1024 && key!=null && key!="") {',
    ]
    for token, line in recipes.items():
        if line.startswith(
            (
                "TerrainShowRegion(",
                "PlayerSetBounds(",
                "CameraSetBounds(",
                "RegionPlayableMapSet(",
                "libNtve_gf_ShowHideDoodadsInRegion(",
            )
        ):
            final.append(f'        if (key=="{token}") {{ {line} }}')
    final += ["        i+=1;", "        key=UMSX_Read(i);", "    }", "}"]
    if len(final) > 9:
        repaint += final
    return code, runtime + "\n" + "\n".join(extra), "\n".join(repaint), "\n".join(report) + "\n"


# Only rename the callee token. Arguments, comments and string offsets are preserved.
from .analysis.actions import SCRIPT_ACTIONS

OBSERVERS = frozenset(SCRIPT_ACTIONS)


def unit_animations(source):
    """Keep arbitrary unit expressions single-evaluation, even inside another call."""
    pattern = re.compile(
        r"\blibNtve_gf_(PlayAnimation|ClearAnimation|SetAnimationTimeScale|SetAnimationTime|SetAnimationDuration|SetAnimationCompletion|TurnAnimationPropertiesOn|TurnAnimationPropertiesOnWithBlendInOut|TurnAnimationPropertiesOff|TurnAllAnimationPropertiesOff)"
        r"\s*\(\s*(?:libNtve_gf_MainActorofUnit|(?P<scope>ActorFromScope\s*\(\s*ActorScopeFromUnit))\s*\("
    )
    masked = clean(source)
    edits = []
    for m in pattern.finditer(masked):
        depth = 1
        for end in range(m.end(), len(masked)):
            if masked[end] == "(":
                depth += 1
            elif masked[end] == ")":
                depth -= 1
                if not depth:
                    if m["scope"]:
                        tail = re.match(r'\s*,\s*"::Main"\s*\)', source[end + 1:])
                        if not tail:
                            break
                        close = end + 1 + tail.end()
                    else:
                        close = end + 1
                    if re.match(r"\s*[),]", masked[close:]) and not re.search(r"/[/*]",source[m.start():m.end()]):
                        edits.extend([(m.start(), m.end(), "UMSX_" + m[1] + "("), (end, close, "")])
                    break
    for start,end,value in reversed(sorted(edits)):
        source = source[:start] + value + source[end:]
    return source


def index_table_names(source):
    """Preserve the evaluation of the name argument, including computed names."""
    if "DataTableSet" not in source:
        return source
    from .frontend.calls import calls

    edits = []
    for call in calls(source, prefix="DataTableSet"):
        if len(call.args) != 3 or call.args[0] != "true":
            continue
        if call.args[1].startswith(('"UMS', 'UMSX_TableKey(')):
            continue
        # The same expression can occur in a preceding comment. Only the
        # argument tokens identify the key, even for nested calls.
        start, end = call.spans[1]
        edits.extend(((start, "UMSX_TableKey("), (end, ")")))
    if not edits:
        return source
    parts = []
    cursor = 0
    for pos, text in sorted(edits):
        parts.extend((source[cursor:pos], text))
        cursor = pos
    parts.append(source[cursor:])
    return "".join(parts)


def observed_adapter(source):
    """Keep the generated inherited-alpha reset out of the map fade journal."""
    from .templates import galaxy

    reset = galaxy("TransparentLayout49").strip()
    if "void UMSF49_RestoreTransparent(" not in source:
        return observed_calls(source)
    if source.count(reset) != 1:
        raise ValueError("Missing or ambiguous transparent layout restore helper")
    before, after = source.split(reset)
    return observed_calls(before) + reset + observed_calls(after)


def observed_calls(source):
    """Apply library wrappers once without re-evaluating the original arguments."""
    source = index_table_names(source)
    if "MainActorofUnit" in source or "ActorScopeFromUnit" in source:
        source = unit_animations(source)
    # Keep unit resolution and random choices single-evaluation, even for empty groups.
    for pattern, replacement in (
        (
            r"^([ \t]*)CameraPan\((\w+),\s*UnitGetPosition\(([\w.\[\]]+)\),([^\n;]+)\);",
            r"\1UMSX_PanToUnit(\2,\3,\4);",
        ),
        (
            r'^([ \t]*)UnitGroupIssueOrder\(([\w.\[\]]+),\s*OrderTargetingPoint\((AbilityCommand\("[\w]+",\s*\d+\)),\s*UnitGetPosition\((UnitGroupRandomUnit\([^\n;]*\))\)\),\s*(c_orderQueue\w+)\);',
            r"\1UMSX_GroupOrderAtUnit(\2,\3,\4,\5);",
        ),
        (
            r'^([ \t]*)UnitIssueOrder\((\w+),\s*OrderTargetingPoint\((AbilityCommand\("[\w]+",\s*\d+\)),\s*UnitGetPosition\((UnitGroupRandomUnit\([^\n;]*\))\)\),\s*(c_orderQueue\w+)\);',
            r"\1UMSX_OrderAtUnit(\2,\3,\4,\5);",
        ),
    ):
        masked = clean(source)
        source = re.sub(
            pattern,
            lambda m, template=replacement, code=masked: (
                m.expand(template) if code[m.start() : m.end()].strip() else m[0]
            ),
            source,
            flags=re.MULTILINE,
        )
    simple = re.compile(
        r'(?m)^([ \t]*)UnitIssueOrder\((\w+),\s*Order\(AbilityCommand\(("[A-Za-z0-9_]+"),\s*(\d+)\)\),\s*(c_orderQueue\w+)\);'
    )
    # Rewrite standalone orders without duplicating expressions or touching comments.
    tokens = clean(source)
    source = simple.sub(
        lambda m: (
            m.expand(r"\1UMSX_IssueSimple(\2,\3,\4,\5);")
            if "UnitIssueOrder" in tokens[m.start() : m.end()]
            else m[0]
        ),
        source,
    )
    from .analysis.actions import route_observers
    return route_observers(source)
