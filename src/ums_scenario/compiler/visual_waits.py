"""Preserve the wait boundary and the target of an animated control."""

import re

from ..source import arguments, clean


def lower_blocking_fades(actions):
    """Expose the wait inside a literal-duration native fade to the scheduler."""
    changes = []
    for call in re.finditer(r"(?m)^([ \t]*)CinematicFade\(([^\n;]*)\);", clean(actions)):
        args = arguments(actions[call.start(2):call.end(2)])
        if len(args) != 6 or args[-1] != "true":
            continue
        duration = args[1]
        if not re.fullmatch(r"[0-9]+(?:\.[0-9]+)?", duration) or float(duration) <= 0:
            continue
        args[-1] = "false"
        code = f"{call[1]}CinematicFade({', '.join(args)});\n{call[1]}Wait({duration}, c_timeGame);"
        changes.append((call.start(), call.end(), code))
    for start, end, code in reversed(changes):
        actions = actions[:start] + code + actions[end:]
    return actions


def pin_scroll_controls(actions, declarations):
    """Pin only AST-proven position targets. Keep comments and subsequent reads intact."""
    if not all(token in actions for token in ("Wait", "DialogControlSetPosition", "DialogControlLastCreated")):
        return actions, declarations
    from ..frontend.recovery_ast import scroll_targets
    from ..parser.lexer import tokens
    from itertools import islice
    edits = []
    for start, *refs in scroll_targets(actions):
        # Keep the existing frame key for indented single-line loop headers.
        line = actions.rfind("\n", 0, start)+1
        if not actions[line:start].strip():
            start = line
        name = f"uwScrollControl{start}"
        if name in actions or name in declarations:
            continue
        replacements = []
        for pos in refs:
            parts = list(islice(tokens(actions[pos:pos+256]), 3))
            if [x.text for x in parts] != ["DialogControlLastCreated", "(", ")"]:
                break
            replacements.extend((pos+t.start, pos+t.end, name if i==0 else "")
                                for i,t in enumerate(parts))
        else:
            declarations += "\nint " + name + ";\n"
            edits.append((start, start, name + "=DialogControlLastCreated();\n"))
            edits.extend(replacements)
    for start, end, value in sorted(edits, reverse=True):
        actions = actions[:start] + value + actions[end:]
    return actions, declarations


def pin_portrait_controls(actions, declarations):
    """Use the same control and parent after an asynchronous portrait load."""
    if "PortraitWaitForLoad" not in actions or "DialogControlLastCreated" not in actions:
        return actions, declarations
    import json
    from ..frontend.recovery_ast import _worker_parser
    if "uwPortrait47" in actions+declarations:
        raise ValueError("reserved portrait frame name")
    vm, _ = _worker_parser()
    prefix, suffix = "bool Test(){\n", "\n}"
    result = vm.get("umsPortraitBindings")(prefix+actions+suffix)
    if not result:
        return actions, declarations
    source, names = json.loads(result)
    if len(set(names)) != len(names):
        raise ValueError("multiple portrait waits on one line")
    return source[len(prefix):-len(suffix)], declarations+"".join("\nint "+name+";" for name in names)


def _retire_panel(key, claim):
    """A positive recycled ID may now belong to another running panel."""
    guard = f"UMSL47_Owns({claim},false,{key}) && " if claim else ""
    live = f'"UMS47.D."+IntToString({key})'
    return (f"if ({key}>0 && {guard}DataTableValueExists(true,{live}) && "
            f"DataTableGetBool(true,{live})) {{ UMSL47_DialogDestroy({key}); }}")


def transient_panel(actions,body,parked):
    """Rebuild only a registered panel with a literal constructor and image."""
    if ("UMSL47_DialogLastCreated()" not in actions or "DialogControlLastCreated()" not in actions
            or "libNtve_gf_CreateDialogItemImage" not in actions or "uwPanel47" in body):
        return actions,[]
    import json
    from ..frontend.recovery_ast import _worker_parser,_parser_input
    vm,_=_worker_parser()
    plan=vm.get("umsTransientPanel")(_parser_input("bool Test(){\n"+actions+"\n}"))
    if not plan:
        return actions,[]
    key,init,images,phases,claim=json.loads(plan)
    lines=actions.splitlines()
    replay=["if (uwPanel47Phase>0) {",
            "    " + _retire_panel(key, claim),
            *("    "+stmt for stmt in init)]
    for i,(line,stmt) in enumerate(images,1):
        if lines[line-1].strip()!=stmt:
            raise ValueError("ambiguous image variant")
        lines[line-1]+=f"\nuwPanel47Image={i};"
        replay.append(f"    if (uwPanel47Image=={i}) {{ {stmt} }}")
    for i,(line,ops) in enumerate(phases,1):
        if not lines[line-1].strip().startswith("Wait("):
            raise ValueError("ambiguous panel suspension")
        lines[line-1]=f"uwPanel47Phase={i};\n"+lines[line-1]+"\nuwPanel47Phase=0;"
        if ops and i<len(phases):
            replay.append(f"    if (uwPanel47Phase>{i}) {{ "+" ".join(ops)+" }")
    parked.extend([("int","uwPanel47Image"),("int","uwPanel47Phase")])
    return "\n".join(lines),replay+["}"]


def panel_plan(actions, groups):
    """Determine replay-only local reads before allocating the saved frame."""
    if ("libNtve_gf_CreateDialogItemImage(" not in actions
            or "UMSL47_DialogControlLastCreated()" not in actions):
        return None
    import json
    from ..frontend.recovery_ast import _worker_parser, _parser_input
    vm, _ = _worker_parser()
    plan = vm.get("umsPanelSequence")(_parser_input("bool Test(){\n"+actions+"\n}"),json.dumps(groups))
    return json.loads(plan) if plan else None


def bind_sequence_locals(info, data, tree):
    """Replace temporary handles with frame-scoped property samples."""
    from ..presentation import binding_key

    if not info.get("localItems") and not info.get("anonymousItems"):
        return
    selected = set()
    claims = info["claimedItems"]
    for phase, child, index, stmt, op in info["localItems"]:
        if ("int",child) not in data:
            continue
        if tree[index]!=stmt or info["ops"][op]!=[phase,stmt]:
            raise ValueError("Sequence local moved after analysis")
        address = '"'+binding_key(child,"Control")+'"'
        if any(c[2]==address for c in claims):
            raise ValueError("Duplicate sequence local key")
        capture = child+"=UMSL47_DialogControlLastCreated();"
        tree[index] = capture
        info["ops"][op][1] = capture
        claims.append([phase,child,address,index,capture,op])
        selected.add(child)
    anonymous = set()
    for phase, index, op, stmt in info.get("anonymousItems",()):
        if tree[index]!=stmt or info["ops"][op][0]!=phase:
            raise ValueError("Anonymous sequence child moved after analysis")
        child = f"lv_umsSequence50_{op}"
        address = '"'+binding_key(child,"Control")+'"'
        if any(c[2]==address for c in claims):
            raise ValueError("Duplicate anonymous sequence key")
        claims.append([phase,child,address,index,stmt,op])
        anonymous.add(child)
    info["anonymousNames"] = anonymous
    info["frameItems"] = selected | anonymous
    data[:] = [(kind,v) for kind,v in data if v not in selected]


def bind_sequence_parent(info, tree, locals_, source):
    """Pin only the top-level constructors proven by the Recovery sequence.

    This local lives on the running stack. A loaded worker gets a fresh value
    from the reconstructed panel, never the old engine handle from the bank.
    """
    pins = info.get("pins", ())
    reads = info.get("cursorReads", ())
    claims = info.get("claimedItems", ())
    if not pins and not reads and not claims:
        return
    # A companion creates children under a panel published by another
    # worker. Only the owner has a local constructor statement to check.
    binding = info["binding"]
    if not binding and (pins or info["owns"]):
        raise ValueError("missing sequence owner publication")
    edits = list(pins)
    captures = {}
    for (_, make, _, original), use, _, old, replacement in reads:
        captures[make] = original
        edits.append((use, old, replacement))
    expected = [*captures.items(), *((i, old) for i, old, _ in edits)]
    if binding:
        expected.append(binding)
    if any(i >= len(tree) or tree[i] != original for i, original in expected):
        raise ValueError("panel statements changed after ownership analysis")
    additions = {}
    if claims and "uwPinnedChild50" in source:
        raise ValueError("reserved sequence child local already in use")
    for n, (_, child, _, i, stmt, _) in enumerate(claims):
        if i >= len(tree) or tree[i] != stmt or i in additions:
            raise ValueError("sequence child changed after ownership analysis")
        locals_.extend([f"int uwPinnedChild50_{n}=0;", f'string uwPinnedChild50_{n}Stamp="";'])
        if child in info.get("anonymousNames", ()):
            if child in source:
                raise ValueError("Reserved anonymous sequence local already in use")
            locals_.append(f"int {child}=0;")
        additions[i] = _pin_child(n, child, info)
    if pins:
        if "uwSequenceOwner48" in source:
            raise ValueError("reserved panel local already in use")
        locals_.append("int uwSequenceOwner48;")
        additions[binding[0]] = "uwSequenceOwner48="+info["key"]+";"
    if reads:
        if "uwSequenceItem50" in source:
            raise ValueError("reserved control local already in use")
        locals_.append("int uwSequenceItem50;")
        for i in captures:
            additions[i] = _capture_item() + additions.get(i, "")
    for i, _, replacement in edits:
        tree[i] = replacement
    for i in sorted(additions, reverse=True):
        tree.insert(i+1, additions[i])


def _pin_child(n, child, info):
    local = f"uwPinnedChild50_{n}"
    capture = child+"=UMSL47_DialogControlLastCreated(); " if child in info.get("anonymousNames",()) else ""
    return capture+f"{local}={child}; {local}Stamp=UMSW_ChildStamp50({local});"


def park_children(claims, phase):
    for n, (step, _, address, *_) in enumerate(claims):
        if phase >= step:
            local = f"uwPinnedChild50_{n}"
            yield f"UMSW_PinChild50(uwSlot,{address},{local},{local}Stamp);"


def _capture_item():
    # Always derive the ID from the freshly allocated child, never the bank.
    return "uwSequenceItem50=DialogControlLastCreated();"


def panel_sequence(info, fields):
    """Project literal panel constructors and bindings from direct wait phases."""
    if not info:
        return []
    key = info["key"]
    stamp = '"UMS47.Sequence."+IntToString('+key+')'
    lines = []
    if info["owns"]:
        lines += ["// Restore literal panel owner before companion workers.",
                  _retire_panel(key, info.get("claim"))]
    else:
        lines.append(f"if ({key}>0 && DataTableValueExists(true,{stamp}) && DataTableGetInt(true,{stamp})==uwEpoch) {{")
    phase = 0
    reads = info.get("cursorReads", ())
    captures = {creator[2] for creator, *_ in reads}
    replacements = {op: replacement for _, _, op, _, replacement in reads}
    claims = info.get("claimedItems", ())
    pins = {op: _pin_child(n, child, info) for n, (_, child, _, _, _, op) in enumerate(claims)}
    for op, (step, stmt) in enumerate(info["ops"]):
        if step != phase:
            if phase:
                lines.append("}")
            lines.append(f"if (uwPc>={step}) {{")
            phase = step
        lines.append("    "+replacements.get(op, stmt))
        # As on the fresh path, capture the cursor before any stamp helper.
        if op in captures:
            lines.append("    "+_capture_item())
        if op in pins:
            lines.append("    "+pins[op])
    lines.append("}")
    # Apply the saved fade after the final projected setter. A constructor
    # later than the parked instruction has no live child to restore.
    for n, (step, child, address, *_) in enumerate(claims):
        resume = "UMSW_ResumeLocal50" if child in info.get("frameItems",()) else "UMSW_ResumeFade50"
        lines.append(f"if (uwPc>={step}) {{ {resume}({address},{child},{key},{step},uwSlot); UMSW_PinChild50(uwSlot,{address},uwPinnedChild50_{n},uwPinnedChild50_{n}Stamp); }}")
    for local in sorted(set(info["locals"])):
        if local in fields:
            lines.append(f"{fields[local]}[uwSlot]={local};")
    if info["owns"]:
        if info.get("pins"):
            lines.append(f"uwSequenceOwner48={key};")
        lines.append(f"DataTableSetInt(true,{stamp},uwEpoch);")
    else:
        lines.append("}")
    return lines
