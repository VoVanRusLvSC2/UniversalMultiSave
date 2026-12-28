"""Cross-check the packed prepare/preflight routes against indexed UI plans."""
from .packed_tokens import compact_script
from collections import defaultdict

from ..presentation import binding_key


def _check_stacking(section, path, group, owner_key, call):
    """Check that the marker belongs to this parent and this row only."""
    if len(group) < 2:
        return
    marker = f'"UMS49.repair."+"{owner_key}"+"_"+IntToString(i0)'
    # The table observer may wrap dynamic keys when the map is packed.
    section = section.replace(f"UMSX_TableKey({marker})", marker)
    before, _, after = section.partition(call)
    clear = f"DataTableValueRemove(true,{marker})"
    check = f"DataTableValueExists(true,{marker})"
    write = f"DataTableSetBool(true,{marker},true)"
    if path == group[0]:
        valid = clear in before
    else:
        valid = f"if({check}&&" in before and f"UMSL47_DialogControlDestroy({path})" in before
    if not valid or (clear if path == group[-1] else write) not in after:
        raise ValueError(f"Incorrect sibling repair route for {path}")


def _verify_images(words, ends, plans, rows):
    images = {}
    for row in rows:
        if not row.startswith("IndexedImageCheck49\t"):
            continue
        _, kind, path, mode = row.split("\t")
        key = '"' + binding_key(path, kind) + '"'
        if (key in images or key not in plans or kind != "Control" or mode not in {"fixed", "fade"}
                or plans[key][2] != "libNtve_gf_CreateDialogItemImage"):
            raise ValueError(f"Invalid indexed image route for {path}")
        images[key] = path
    if not images:
        return
    phases = {"UMS_AutoSave": "UMSL48_CheckArtwork(k,{})",
              "UMS_AutoCheckFields": "!UMSL48_HasArtwork(k)",
              "UMSX_Prepare": "UMSX_CheckStock47(k,{0});UMSX_CheckStartupImage47(k,{0})"}
    pending = {(phase, key) for phase in phases for key in images}
    for i, fn in enumerate(words):
        if fn not in phases or words[i+1:i+2] != ["("]:
            continue
        start = ends[i+1]+1
        if words[start] != "{":
            continue
        positions = [j for j in range(start+2, ends[start])
                     if words[j-1] == "=" and words[j].startswith('"A')]
        for pos, stop in zip(positions, positions[1:]+[ends[start]]):
            key = words[pos]
            if key not in images:
                continue
            section = words[pos:stop]
            native = phases[fn].lstrip("!").split("(")[0]
            if native in section and phases[fn].format(images[key]) in "".join(section):
                pending.discard((fn, key))
    if pending:
        raise ValueError(f"Missing indexed image checks {sorted(pending)}")


def verify_indexed_families(stream, ends, rows):
    plans = {}
    siblings = defaultdict(list)
    for row in rows:
        if not row.startswith("IndexedWidget48\t"):
            continue
        _, path, parent, constructor, dynamic = row.split("\t")
        kind = "Dialog" if parent == "-" else "Control"
        key = '"' + binding_key(path, kind) + '"'
        if key in plans:
            raise ValueError(f"Duplicate indexed UI route for {path}")
        plans[key] = (path, parent, constructor, dynamic.split(","))
        if parent != "-":
            siblings[parent].append(path)
    words = [token.text for token in stream]
    _verify_images(words, ends, plans, rows)
    if not plans:
        return 0
    actual = defaultdict(list)
    phases = ("UMS_AutoPrepareFields", "UMS_AutoCheckFields")
    seen = set()
    for i, fn in enumerate(words):
        if fn not in phases or words[i+1:i+2] != ["("]:
            continue
        start = ends[i+1] + 1
        if words[start] != "{":
            continue
        positions = [j for j in range(start+2, ends[start])
                     if words[j-1] == "=" and words[j].startswith('"A')]
        for pos, stop in zip(positions, positions[1:]+[ends[start]]):
            key = words[pos]
            if key not in plans:
                continue
            path, parent, constructor, dynamic = plans[key]
            if (fn, key) in seen:
                raise ValueError(f"Repeated {fn} for {path}")
            seen.add((fn, key))
            section = "".join(words[pos+1:stop])
            if fn == phases[1]:
                for item, test in (("@offsetX","HasOffsets"), ("@offsetY","HasOffsets"), ("@artwork","HasArtwork"), ("@caption","HasCaption"), ("@tint","HasTint")):
                    if item in dynamic and f"!UMSL48_{test}(k)" not in section:
                        raise ValueError(f"Unchecked {item} for {path}")
                continue
            if parent != "-":
                actual[parent].append(path)
                prefix = binding_key(parent, "Dialog")
                stamp = f'UMSL47_Owns("{prefix}"+"_"+IntToString(i0),false,{parent})'
                call = f"{constructor}({parent},"
                _check_stacking(section, path, siblings[parent], prefix, call)
                if call not in section or stamp not in section.partition(call)[0]:
                    raise ValueError(f"Missing generation guard for {path}")
                if f"UMSL47_ChildLive({path},{parent})" not in section.partition(call)[2]:
                    raise ValueError(f"Missing child check for {path}")
            for item, value in (("@offsetX",'UMS_LoadInt(k+"surfx")'), ("@offsetY",'UMS_LoadInt(k+"surfy")'),
                                ("@artwork","UMSL48_Artwork(k)"), ("@caption","UMSL48_Caption(k)"), ("@tint","UMSL48_Tint(k)")):
                if item in dynamic and value not in section:
                    raise ValueError(f"Missing {item} for {path}")
    if actual != siblings or len(seen) != 2 * len(plans):
        raise ValueError("Missing or reordered indexed UI factory")
    return len(plans)


def verify_anonymous_call(words, claim, target, creator):
    """The source must claim the actual constructor result in the same slot."""
    # The array target and registration wrapper are outside the constructor.
    # Walk back to the preceding statement boundary, ignoring literal contents.
    start = claim - 2
    while start >= 0 and words[start] not in (";", "{", "}"):
        start -= 1
    statement = words[start+1:claim]
    prefix = [*target, "=", "UMSL47_RegisterControl", "("]
    rest = statement[len(prefix):]
    if (statement[:len(prefix)] != prefix or len(rest) < 9
            or rest[0] not in (creator, "UMSX_"+creator)
            or rest[1:6] != ["(", "DialogLastCreated", "(", ")", ","]
            or rest[-3:] != [")", ")", ";"]):
        raise ValueError(f"Incorrect anonymous control capture for {target[0]}")
    depth = 0
    for word in rest[1:-3]:
        depth += (word == "(") - (word == ")")
        if depth <= 0:
            raise ValueError(f"Detached anonymous control result for {target[0]}")
    if depth != 1:
        raise ValueError(f"Unbalanced anonymous control capture for {target[0]}")


def _wait_bodies(stream, ends, expected):
    bodies = {}
    for i, token in enumerate(stream[:-2]):
        if token.text not in expected or stream[i+1].text != "(":
            continue
        brace = ends[i+1]+1
        if stream[brace].text == "{":
            if token.text in bodies:
                raise ValueError("Repeated wait function "+token.text)
            bodies[token.text] = "".join(t.text for t in stream[brace:ends[brace]])
    return bodies


def verify_motion_panels(stream, ends, rows):
    """Match the frame, creation, and teardown of private image animations."""
    owners = ["UMSW_Run"+row.split("\t")[1] for row in rows if row.startswith("MotionPanel48\t")]
    if not owners:
        return 0
    expected = set(owners) | {"UMSW_Load", "UMSW_Fields", "UMSW_Validate"}
    bodies = _wait_bodies(stream, ends, expected)
    if (len(owners) != len(set(owners))
            or "UMSW48_ReleaseMotion(uwDatamotion1[i],uwDatamotionepoch1[i])" not in bodies.get("UMSW_Load","")
            or "UMSW48_MotionLive(uwDatamotion1[i],uwDatamotionepoch1[i])" not in bodies.get("UMSW_Fields","")
            or 'UMS_LoadBool(k+"motion1")' not in bodies.get("UMSW_Validate","")):
        raise ValueError("Incomplete moving panel frame")
    for owner in owners:
        body = bodies.get(owner, "")
        if (body.count("uwMotion48Panel=UMSW48_BeginMotion(UMSL47_DialogCreate(")!=2
                or body.count("uwMotion48Image=UMSL47_DialogControlLastCreated();")<2
                or body.count("uwMotion48Image=UMSL47_DialogControlLastCreated();")!=body.count("CreateDialogItemImage(uwMotion48Panel,")+body.count("CreateDialogItemLabel(uwMotion48Panel,")
                or body.count("uwDatamotion1[uwSlot]=uwMotion48Panel;")!=2
                or body.count('uwMotion48Generation=UMSL47_Epoch("UMS47.DG."+IntToString(uwMotion48Panel));')!=2
                or body.count("uwDatamotionepoch1[uwSlot]=uwMotion48Generation;")!=2
                or "uwMotion48Generation=uwDatamotionepoch1[uwSlot];" not in body
                or body.count("UMSW48_ReleaseMotion(uwMotion48Panel,uwMotion48Generation);")!=1
                or "DialogLastCreated()" in body):
            raise ValueError("Moving panel escaped its invocation "+owner)
    return len(owners)


def verify_overlays(stream, ends, rows):
    """Check both the worker and the bank path after final script packaging."""
    entries = [row.split("\t")[1:] for row in rows if row.startswith("Overlay48\t")]
    if not entries:
        return 0
    calls = {
        "UMSW_Save": "UMSW48_SaveOverlays()",
        "UMSW_Load": "UMSW48_LoadOverlays()",
        "UMSW_Validate": "UMSW48_CheckOverlays()",
        "UMSW48_SaveOverlays": "UMSX_Control(row,id,true)",
        "UMSW48_LoadOverlays": "UMSX_Control(row,id,false)",
        "UMSW48_CreateImage": "UMSL47_RegisterControl(UMSX_libNtve_gf_CreateDialogItemImage(panel,",
        "UMSW48_CreatePanel": "UMSL47_DialogCreate(",
    }
    owners = {"UMSW_Run"+owner for owner, _ in entries}
    if len(owners)!=len(entries):
        raise ValueError("Duplicate wait overlay owner")
    bodies = _wait_bodies(stream, ends, owners | set(calls) | {"UMSW_Fields"})
    for fn, required in calls.items():
        if required not in bodies.get(fn, ""):
            raise ValueError("Missing overlay path "+fn)
    for owner, slot in entries:
        cell = "uwData"+slot
        body = bodies.get("UMSW_Run"+owner, "")
        codec = bodies.get("UMSW_Fields", "")
        required = (f"uwOverlay48=UMSW48_NewOverlay({owner});", "UMSW48_AddImage(uwOverlay48,",
                    f"uwOverlay48={cell}[uwSlot];", f"{cell}[uwSlot]=uwOverlay48;")
        if (not all(part in body for part in required)
                or f"UMS_SaveInt(k,{cell}[i]);" not in codec
                or f"{cell}[i]=UMS_LoadInt(k);" not in codec
                or f'owner=={owner}&&!UMSW48_ValidOverlayRef(k+"{slot}",owner)' not in bodies["UMSW_Validate"]):
            raise ValueError("Incomplete overlay binding "+owner)
    return len(entries)


def _verify_scroll_frames(stream, ends, rows, entries, bodies, scroll):
    """Match the exact frame, constructor pair, placement writer and preflight."""
    factories = set()
    for field, parent, *_ in scroll:
        factories.add("UMSX_UI"+binding_key(parent, "Dialog"))
        factories.add("UMSX_Child"+binding_key(field, "Control"))
    plans = _wait_bodies(stream, ends, factories)
    packed = compact_script(stream)
    for field, parent, fn, local, count in scroll:
        key = binding_key(field,"Control")
        slots = [(owner, cell) for owner, name, var, cell in entries
                 if name+"_Func"==fn and var==local]
        if len(slots)!=1 or int(count)<1:
            raise ValueError("Missing scrolling frame "+fn)
        owner, cell = slots[0]
        body = bodies["UMSW_Run"+owner]
        import re
        from ..compiler.loop_cursor import any_of
        prefix = f"ScrollSlot50\t{owner}\t{cell}\t{field}\t"
        records = [r[len(prefix):] for r in rows if r.startswith(prefix)]
        if len(records)!=1:
            raise ValueError("Missing scrolling slot "+field)
        steps = records[0].split(",")
        stored = [pc for pc,block in re.findall(
            r"UMSW_Park\("+owner+r",(\d+),(.*?)(?=UMSW_Park\(|$)",body)
                  if f"{cell}[uwSlot]={local};" in block]
        live = any_of("step=="+pc for pc in steps).replace(" ","")
        suffix = cell.removeprefix("uwData")
        check = f'owner=={owner}&&!UMSF50_ScrollSlot(k+"{suffix}","{key}",({live}))'
        if steps!=stored or packed.count(check)!=1:
            raise ValueError("Unverified scrolling frame steps "+field)
        capture = f"{local}={field};"
        store = f"{cell}[uwSlot]={local};"
        route = f"BuilderControl49\tControl\t{field}\t{parent}\tc_triggerControlTypeLabel\tChild\tDialogControlSetPosition"
        if (body.count(capture)!=1 or store not in body or rows.count(route)!=1
                or body.count("DialogControlSetPosition("+local+",")!=int(count)
                or f'UMS_LoadInt("{key}Child")==0' not in packed
                or f'UMSF49_Built("{key}",0,0,c_triggerControlTypeLabel,true,false)' not in packed):
            raise ValueError("Incomplete scrolling label binding "+field)
        for factory in ("UMSX_UI"+binding_key(parent,"Dialog"), "UMSX_Child"+key):
            code = plans.get(factory,"")
            if (code.count("libNtve_gf_CreateDialogItemLabel(")!=1
                    or code.count("libNtve_gf_SetDialogItemStyle(")!=1
                    or code.count(field+"=DialogControlLastCreated();")!=1
                    or "Wait(" in code or "DialogControlSetPosition(" in code):
                raise ValueError("Invalid scroll constructor "+factory)


def verify_frame_controls(stream, ends, rows):
    """Match restored locals to their typed cells and stable key codec."""
    entries = [row.split("\t")[1:] for row in rows if row.startswith("WaitControl48\t")]
    labels = [row.split("\t")[1:] for row in rows if row.startswith("DelayedLabel50\t")]
    scroll = [r.split("\t")[1:] for r in rows if r.startswith("ScrollFrame50\t")]
    if not entries and not labels and not scroll:
        return 0
    expected = {"UMSW_Run"+row[0] for row in entries} | {"UMSW_Fields"}
    bodies = _wait_bodies(stream, ends, expected)
    codec = bodies.get("UMSW_Fields", "")
    seen = set()
    for owner, name, local, cell in entries:
        body = bodies.get("UMSW_Run"+owner, "")
        if not cell.startswith("uwDatacontrol") or (owner,cell) in seen:
            raise ValueError("Invalid control frame layout "+name)
        seen.add((owner,cell))
        if f"{local}={cell}[uwSlot];" not in body:
            raise ValueError("Missing wait control restoration "+name+"."+local)
        if (f"UMS_SaveString(k,UMSW_Key({cell}[i]));" not in codec
                or f"{cell}[i]=UMSW_Button(UMS_LoadString(k));" not in codec):
            raise ValueError("Missing wait control binding "+cell)
    if scroll:
        _verify_scroll_frames(stream, ends, rows, entries, bodies, scroll)
    if labels:
        factories = {tuple(row.split("\t")[1:3]) for row in rows
                     if row.startswith("ScalarWidgetFactory\t")}
        for parent, child, callback, local, actions in labels:
            slots = [(owner, cell) for owner, name, var, cell in entries
                     if name == callback and var == local]
            if not slots or not {("Dialog",parent), ("Control",child)} <= factories:
                raise ValueError(f"Missing delayed label route for {parent}")
            for owner, cell in slots:
                body = bodies["UMSW_Run"+owner]
                capture = f"{local}={child};"
                stored = f"{cell}[uwSlot]={local};"
                cleared = f"{local}=0;"
                import re
                from collections import Counter
                for action, count in Counter(actions.split(",")).items():
                    names = {action, "UMSX_"+action}
                    if action == "DialogControlFadeTransparency":
                        names.add("UMSX_Fade")
                    # Count full identifier calls. Wrapped NativeLib calls
                    # also contain the unprefixed spelling as a suffix.
                    hits = sum(len(re.findall(r"(?<!\w)"+name+r"\("+local+",", body)) for name in names)
                    if hits != count:
                        raise ValueError(f"Unbound delayed label action {parent} {action}")
                if (body.count(capture)!=1 or body.count(cleared)!=1 or
                        not body.index(capture)<body.find(stored)<body.index(cleared)):
                    raise ValueError(f"Invalid delayed label frame for {parent}")
    return len(entries)


def check_borrowed_sources(words, expected, seen):
    """Match the stamped subscript vector to the target in the packed script."""
    for i, word in enumerate(words):
        if word != "UMSL47_Claim" or i < 2 or i+2 >= len(words):
            continue
        key = words[i+2]
        if key not in expected:
            continue
        target = expected[key]
        start = i - len(target) - 1
        args = ["(", key]
        if start < 0 or words[i-1] != "=":
            raise ValueError(f"Unassigned worker claim {key}")
        for offset, token in enumerate(target):
            actual = words[start+offset]
            if offset and target[offset-1] == "[":
                if not actual.isidentifier() and not actual.isdecimal():
                    raise ValueError(f"Computed worker slot {key}")
                args.extend(["+", '"_"', "+", "IntToString", "(", actual, ")"])
            elif token != actual:
                raise ValueError(f"Incorrect worker claim target {key}")
        args.extend([",", "true", ",", "UMSL47_DialogControlLastCreated", "(", ")", ")", ";"])
        if words[i+1:i+1+len(args)] != args:
            raise ValueError(f"Incorrect worker claim coordinates {key}")
        seen.add(key)


def separate_window_claims(stream, sites):
    """Match replay slots to the source worker without counting them as source claims."""
    from ..parser.lexer import pairs
    ends = pairs(stream)
    words = [t.text for t in stream]
    outside = words.copy()
    workers = _wait_bodies(stream, ends, {"UMSW_Run"+site for site in sites})
    for i, name in enumerate(words[:-2]):
        site = name.removeprefix("UMSW49_PrepareWindow")
        if site == name or site not in sites or words[i+1] != "(":
            continue
        start = ends[i+1]+1
        if words[start] != "{":
            continue
        stop = ends[start]
        body = words[start:stop]
        worker = workers.get("UMSW_Run"+site, "")
        seen = set()
        for j, token in enumerate(body[:-2]):
            if token != "UMSL47_Claim":
                continue
            key = body[j+2]
            left = j
            while left and body[left-1] not in {";", "{", "}"}:
                left -= 1
            right = ends[start+j+1]-start
            if (left == j or body[j-1] != "=" or body[right-4:right+2] !=
                    ["UMSL47_RegisterControl", "(", "child", ")", ")", ";"]):
                raise ValueError(f"Invalid replay in {name}: {key}")
            prefix = "".join(body[left:right-4])
            original = prefix+"UMSL47_DialogControlLastCreated());"
            if worker.count(original) != 1 or original in seen:
                raise ValueError(f"Unmatched window replay in {name}: {key}")
            seen.add(original)
            outside[start+j] = ""
    return outside
