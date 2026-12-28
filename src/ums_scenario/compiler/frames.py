"""Allocate typed slots for simultaneously parked handlers."""

import hashlib
import re

from .loop_cursor import any_of, cursor_fields
from ..source import TYPES
from ..templates import galaxy

CAPACITY = 512
MAX_OWNERS = 1024

CONTROL_INDEX = galaxy("ControlIndex")


def wait_schema(workers, joins, doodads=()):
    layout = "groups2:" if any(
        set(item[3]) & {"unitgroup", "playergroup"} for item in workers.values()
    ) else ""
    # Doodad frame values are ordinals into the generated manifest.
    # An added or removed literal can otherwise redirect an old frame.
    if any(item[3].get("doodad") for item in workers.values()):
        layout += "doodad47:" + repr(tuple(doodads)) + ":"
    digest = hashlib.sha256((layout + repr(workers)).encode()).hexdigest()[:16]
    if joins:
        digest = hashlib.sha256(("join2:" + digest).encode()).hexdigest()[:16]
    return digest


def prior_workers(workers):
    """Reconstruct only the pre-0.41.3 spill instructions for schema comparison."""
    prior = workers.copy()
    for owner, (name, code, count, widths) in workers.items():
        if not widths.get("unit"):
            continue
        # The prologue restores each typed slot to the same local at every PC.
        slots = {slot: var for var, slot in re.findall(
            r"(?m)^        (\w+(?:\[\d+\])*)=(uwDataunit\d+\[uwSlot\]);$", code
        )}
        def spill(match):
            slot = match[2]
            if slot not in slots:
                return match[0]
            return f"{match[1]}{slot}={slots[slot]};"
        old = re.sub(r"(?m)^( +)(uwDataunit\d+\[uwSlot\])=null;$", spill, code)
        if old != code:
            prior[owner] = (name, old, count, widths)
    return prior


SCROLL_CHECKS = "        /* UMSF50: pending scroll checks */"


def bind_scroll_checks(runtime, wait_report, review):
    """Only typed children write a Child marker. Other slots use normal control validation."""
    if SCROLL_CHECKS not in runtime:
        return runtime
    from ..presentation import binding_key
    children = {row.split("\t")[2] for row in review.splitlines()
                if row.startswith("ChildPresence48\tControl\t")}
    checks = []
    for row in wait_report.splitlines():
        if not row.startswith("ScrollSlot50\t"):
            continue
        _, owner, cell, field, steps = row.split("\t")
        if field in children:
            key = binding_key(field, "Control")
            live = any_of(f"step=={pc}" for pc in steps.split(","))
            suffix = cell.removeprefix("uwData")
            checks.append(f'        if (owner=={owner} && !UMSF50_ScrollSlot(k+"{suffix}","{key}",({live}))) {{ return false; }}')
    if runtime.count(SCROLL_CHECKS) != 1:
        raise ValueError("Ambiguous scrolling frame validation site")
    return runtime.replace(SCROLL_CHECKS, "\n".join(checks))


def frame_io(workers, skipped, unsafe=(), install=(), refresh=(), observed=False, regions=(), independent_clock=False,doodads=(),startup_regions=(),staging=None,live_controls=None,overlays=None,window_report=None,scroll_checks=(),screen=None):
    """Emit storage sized by the largest set of live variables, not the whole map."""
    widths = {}
    by_kind = {}
    for owner, (name, worker, count, counts) in workers.items():
        for kind, n in counts.items():
            widths[kind] = max(n, widths.get(kind, 0))
            by_kind.setdefault(kind, []).append((owner, n))
    lines = [
        galaxy("WaitRuntime"),
        "trigger[@ownerSlots] uwMap;",
        "int[@ownerSlots] uwLimit;",
    ]
    joins = any("UMSW_Call(uwSlot," in item[1] for item in workers.values())
    if independent_clock:
        # Only the compiler-owned deadline uses this clock. Map expressions
        # reading the paused mission display retain their original semantics.
        workers = {o:(name, body.replace("uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay;",
                                         "uwDeadline[uwSlot]=UMSW_GameNow()+uwDelay;",1), n, widths_)
                   for o,(name,body,n,widths_) in workers.items()}
        lines[0] = lines[0].replace("GameGetMissionTime()", "UMSW_GameNow()")
    from .wait_windows import plan_windows, window_io
    window_factories = {}
    workers, windows = plan_windows(workers, window_report, window_factories)
    if windows:
        lines.append(galaxy("WaitWindow49"))
    if window_factories:
        lines.append("@windowFactories")
    digest = wait_schema(workers, joins, doodads)
    compatible = {digest: None, wait_schema(prior_workers(workers), joins, doodads): None}
    # 0.41 stored no native loop cursor. Accept its other frames, but never
    # resume a loop that cannot provide a saved iteration.
    if any(" // cursor " in w[1] for w in workers.values()):
        old = {o: (name, re.sub(r"(?m)^ +(?:uwLoop\[uwSlot\]=IntLoopCurrent\(\);|if \(uwPc>0\) \{ IntLoopBegin\(uwLoop\[uwSlot\],-?\d+\); \}) // cursor (?:\d+|resume)\n", "", code), n, widths)
               for o, (name, code, n, widths) in workers.items()}
        compatible[wait_schema(old, joins, doodads)] = None
        compatible[wait_schema(prior_workers(old), joins, doodads)] = None
    # Recursive handoff cells must precede callers in every worker order.
    entries = {}
    for owner,(name,body,n,widths_) in workers.items():
        while (match:=re.match(r"\w+ uwArg\d+_\d+;\n",body)):
            lines.append(match[0])
            body=body[match.end():]
        entries[owner]=(name,body,n,widths_)
    workers = entries
    if joins:
        # Keep the optional join machinery out of maps with only timed waits.
        lines.insert(0, "trigger[@slots] uwChild;\nint[@slots] uwParentId;\nint[@slots] uwReturnBool;")
        lines.append(galaxy("WaitJoin"))
    if any("UMSW_LineTime(" in item[1] for item in workers.values()):
        transmission = galaxy("WaitTransmission")
        if independent_clock:
            transmission = transmission.replace("GameGetMissionTime()", "UMSW_GameNow()")
        lines.append(transmission)
    checks = []
    if scroll_checks:
        lines.append(galaxy("ScrollSlot50"))
        checks.append(SCROLL_CHECKS)
        for owner, cell, field, steps in scroll_checks:
            if window_report is not None:
                window_report.append(f"ScrollSlot50\t{owner}\t{cell}\t{field}\t"+",".join(map(str,steps)))
    for owner, (_, worker, _, _) in workers.items():
        name = f"UMSW50_Parent{owner}"
        if f"int {name}() {{" in worker and f"uwHost50={name}();" in worker:
            lines.append(f"int {name}();")
            checks.append(f'        if (owner=={owner} && {name}()<=0) {{ DataTableSetString(true,"UMS.Block","Missing shared dialog "+k); return false; }}')

    if "bitmask" in widths:
        lines.append(galaxy("MaskValue").replace("@prefix","UMSW47_"))
    if "localrect" in widths or "localcircle" in widths:
        lines.append(galaxy("WaitShapes"))
        lines.append(galaxy("PrivateRegion").replace("UMSF47_", "UMSW_"))
    if "region" in widths:
        from .regions import region_runtime
        lines.append(region_runtime(regions,startup_regions))
    if "doodad" in widths:
        from ..analysis.identities import definition
        if not doodads:
            raise ValueError("missing placed doodad manifest")
        lines.append(definition("doodad",doodads).replace("UMS47_doodad","UMSW47_doodad"))
    if "control" in widths:
        lines.append(CONTROL_INDEX)
        lines.append(galaxy("WaitControl48"))
    for kind, n in widths.items():
        for j in range(1, n + 1):
            if kind=="actor":
                lines.append(f"bool[@slots] uwDataactor{j}Saved;")
            lines.append(
                f"{'int' if kind in ('player', 'control', 'image', 'popup', 'motion', 'motionepoch') else 'fixed' if kind=='until' else 'unit' if kind=='visualunit' else 'sound' if kind=='waitsound' else 'region' if kind in ('localrect','localcircle') else kind}[@slots] uwData{kind}{j};"
            )
    if "motion" in widths:
        lines.append(galaxy("WaitMotion48"))
    if "sound" in widths or "waitsound" in widths:
        from ..templates import sound_records
        lines.append(sound_records("UMSW50_Sound"))
    if any("UMSW_StopSound(" in item[1] for item in workers.values()):
        lines.append(galaxy("WaitSounds"))
    if "timer" in widths:
        lines.insert(0,"void UMSW_HoldTimers(bool hold);")
        holds = []
        for j in range(1,widths["timer"]+1):
            owners = any_of(f"uwOwner[i]=={o}" for o,n in by_kind["timer"] if n>=j)
            v = f"uwDatatimer{j}[i]"
            holds.append(f"        if (({owners}) && {v}!=null && TimerGetRemaining({v})>0.0) {{ TimerPause({v},hold); }}")
        lines.append(galaxy("PrivateTimer").replace("@timerSlots","\n".join(holds)))
    lines += [
        "// Copy the live typed fields for one invocation.",
        "void UMSW_Fields(int i,string key,bool save) {",
        "    string k;",
        "    int p;",
        "    int mask;",
    ]
    cursors = cursor_fields(workers)
    if cursors:
        lines.insert(0, "int[@slots] uwLoop;")
        lines.extend(cursors)
    for kind, n in widths.items():
        # Process-local identity is recreated with the panel on resume.
        if kind == "motionepoch":
            continue
        for j in range(1, n + 1):
            v = f"uwData{kind}{j}[i]"
            cond = any_of(
                "uwOwner[i]==" + str(o) for o, m in by_kind[kind] if m >= j
            )
            lines += [f"    if ({cond}) {{", f'        k=key+"{kind}{j}";']
            if kind in ("sound","waitsound"):
                owners = any_of(f"owner=={o}" for o,m in by_kind[kind] if m>=j)
                ref = f'k+"{kind}{j}"'
                # An expired stop-only handle is allowed. A required sound
                # may never have been saved with the untracked sentinel.
                invalid = f"!UMSW50_SoundRecord({ref})"
                if kind=="waitsound":
                    invalid += f" || UMS_LoadInt({ref})<0"
                checks.append(f'        if (({owners}) && ({invalid})) {{ DataTableSetString(true,"UMS.Block","Invalid frame sound "+{ref}); return false; }}')
            if kind == "playergroup":
                save = f"UMS_SaveBool(k,{v}!=null); mask=0; p=0; while (p<c_maxPlayers) {{ if ({v}!=null && PlayerGroupHasPlayer({v},p)) {{ mask=mask | (1<<p); }} p+=1; }} UMS_SaveInt(k,mask);"
                load = f"if (!UMS_LoadBool(k)) {{ {v}=null; }} else {{ mask=UMS_LoadInt(k); {v}=PlayerGroupEmpty(); p=0; while (p<c_maxPlayers) {{ if ((mask & (1<<p))!=0) {{ PlayerGroupAdd({v},UMS_GetMappedPlayer(p)); }} p+=1; }} }}"
            elif kind == "unitgroup":
                # During capture the registry still maps saved IDs back to this world.
                save = (
                    f"UMS_SaveBool(k,{v}!=null); if ({v}!=null) {{ "
                    f"p=UnitGroupCount({v},c_unitCountAll); UMS_SaveInt(k,p); UMS_SaveGroup(k,{v}); "
                    f'if (UnitGroupCount(UMS_LoadGroup(k),c_unitCountAll)!=p) {{ DataTableSetString(true,"UMS.Block","Missing wait group member "+k); }} }}'
                )
                load = (
                    f"if (UMS_LoadBool(k)) {{ {v}=UMS_LoadGroup(k); "
                    f"if (UnitGroupCount({v},c_unitCountAll)!=UMS_LoadInt(k)) {{ uwOwner[i]=0; }} "
                    f"}} else {{ {v}=null; }}"
                )
            elif kind=="waitsound":
                save = (f"p=UMSX_SoundSlot({v}); UMS_SaveInt(k,p); "
                        'if (p<0) { DataTableSetString(true,"UMS.Block","Missing active sound "+k); }')
                load = (f"p=UMS_LoadInt(k); {v}=UMSX_ReplayedSound(p); "
                        f'if (p!=0 && {v}==null) {{ DataTableSetString(true,"UMS.Block","Missing resumed sound "+k); }}')
            elif kind == "sound":
                save = f"UMS_SaveInt(k,UMSX_SoundSlot({v}));"
                load = f"{v}=UMSX_ReplayedSound(UMS_LoadInt(k));"
            elif kind == "timer":
                save = f'if ({v}==null) {{ DataTableSetString(true,"UMS.Block","Missing local timer "+k); }} else {{ UMS_SaveBool(k,true); UMS_SaveReal(k,TimerGetRemaining({v})); }}'
                load = f'{v}=UMSW_LoadPrivateTimer(k);'
                owners = any_of(f"owner=={o}" for o, m in by_kind[kind] if m >= j)
                checks.append(f'        if (({owners}) && !UMS_LoadBool(k+"timer{j}")) {{ DataTableSetString(true,"UMS.Block","Missing local timer "+k); return false; }}')
            elif kind == "point":
                typ = TYPES[kind]
                save = f"UMS_SaveBool(k,{v}!=null); if ({v}!=null) {{ UMS_Save{typ}(k,{v}); }}"
                load = f"if (UMS_LoadBool(k)) {{ {v}=UMS_Load{typ}(k); }} else {{ {v}=null; }}"
            elif kind == "datetime":
                from ..templates import datetime_io
                save, load = datetime_io(v)
            elif kind == "doodad":
                save=f"UMSW47_doodadSave(k,{v});"
                load=f"{v}=UMSW47_doodadLoad(k,null);"
                owners=any_of(f"owner=={o}" for o,m in by_kind[kind] if m>=j)
                checks.append(f'        if (({owners}) && !UMSW47_doodadValid(k+"doodad{j}")) {{ DataTableSetString(true,"UMS.Block","Invalid wait doodad "+k); return false; }}')
            elif kind in ("localcircle", "localrect"):
                circle = str(kind == "localcircle").lower()
                save = f"UMSW_SaveShape(k,{v},{circle});"
                load = f"{v}=UMSW_RebuildShape(k,{circle},null);"
                owners = any_of(f"owner=={o}" for o,m in by_kind[kind] if m>=j)
                checks.append(f'        if (({owners}) && !UMSW_ValidShape(k+"{kind}{j}",{circle})) {{ DataTableSetString(true,"UMS.Block","Invalid wait shape "+k); return false; }}')
            elif kind == "region":
                save = f"UMSW_SaveRegion(k,{v});"
                load = f"{v}=UMSW_LoadRegion(k);"
                owners = any_of(f"owner=={o}" for o, m in by_kind[kind] if m >= j)
                checks.append(f'        if (({owners}) && !UMSW_ValidRegionRecord(k+"region{j}")) {{ DataTableSetString(true,"UMS.Block","Invalid wait region "+k); return false; }}')
            elif kind == "trigger":
                save = f'if ({v}!=null) {{ if (TriggerFind(TriggerGetFunction({v}))!={v}) {{ DataTableSetString(true,"UMS.Block","Ambiguous trigger reference "+k); }} UMS_SaveString(k,TriggerGetFunction({v})); }}'
                load = f'{v}=null; if (UMS_LoadString(k)!="") {{ {v}=TriggerFind(UMS_LoadString(k)); if ({v}==null) {{ uwOwner[i]=0; }} }}'
            elif kind == "bitmask":
                save=f"UMSW47_SaveMask(k,{v});"
                load=f"{v}=UMSW47_LoadMask(k); if (UMS_LoadBool(k) && {v}==null) {{ uwOwner[i]=0; }}"
            elif kind == "until":
                save=f"UMS_SaveReal(k,{v}-GameGetMissionTime());"
                load=f"{v}=GameGetMissionTime()+UMS_LoadReal(k);"
            elif kind == "actor":
                save=f"UMS_SaveBool(k,{v}!=null);"
                load=f"{v}=null; uwDataactor{j}Saved[i]=UMS_LoadBool(k);"
            elif kind == "visualunit":
                save=f"if ({v}!=null && UnitIsValid({v}) && UnitIsAlive({v})) {{ UMS_SaveUnit(k,{v}); UMS_SaveBool(k,true); }} else {{ UMS_SaveBool(k,false); }}"
                load=f"{v}=null; if (UMS_LoadBool(k)) {{ {v}=UMS_LoadUnit(k); }}"
            elif kind == "motion":
                save = f'if (!UMSW48_MotionLive({v},uwDatamotionepoch1[i])) {{ DataTableSetString(true,"UMS.Block","Missing moving panel "+k); }} else {{ UMS_SaveBool(k,true); }}'
                load = f"{v}=0; if (!UMS_LoadBool(k)) {{ uwOwner[i]=0; }}"
                group = any_of(f"owner=={o}" for o,_ in by_kind["motion"])
                checks.append(f'        if (({group}) && !UMS_LoadBool(k+"motion1")) {{ DataTableSetString(true,"UMS.Block","Missing moving panel "+k); return false; }}')
            elif kind in ("image", "popup"):
                # Never store a temporary engine id across a match boundary.
                save = f"UMS_SaveBool(k,{v}>0);"
                load = f"{v}=0; if (!UMS_LoadBool(k)) {{ uwOwner[i]=0; }}"
            elif kind == "control":
                # Ordinary event controls may use other registries. Only
                # checked observed-widget transfers require a live UI record.
                used = any_of(f"owner=={o}" for o, m in by_kind[kind] if m >= j)
                checks.append(f'        if (({used}) && !UMSW48_ValidControlKey(k+"control{j}")) {{ return false; }}')
                owners = (live_controls or {}).get(f"uwDatacontrol{j}")
                if owners:
                    required = any_of(f"owner=={o}" for o in sorted(owners))
                    checks.append(f'        if (({required}) && !UMSW48_ValidControl(k+"control{j}")) {{ return false; }}')
                save = f'if (UMSW_Key({v})=="?") {{ DataTableSetString(true,"UMS.Block","Missing event control "+key); }} UMS_SaveString(k,UMSW_Key({v}));'
                load = (f'{v}=UMSW_Button(UMS_LoadString(k)); if ({v}<0) {{ uwOwner[i]=0; '
                        'DataTableSetString(true,"UMS.VerifyError","Unresolved wait control "+k); }')
            elif kind == "unit":
                save = (
                    f"UMS_SaveBool(k,{v}!=null); UMS_SaveUnit(k,{v}); "
                    f'if ({v}!=null && UMS_LoadUnit(k)!={v}) {{ DataTableSetString(true,"UMS.Block","Missing wait unit "+k); }}'
                )
                load = f"{v}=UMS_LoadUnit(k); if (UMS_LoadBool(k) && {v}==null) {{ uwOwner[i]=0; }}"
            elif kind == "player":
                save = f"UMS_SaveInt(k,{v});"
                load = f"{v}=UMS_GetMappedPlayer(UMS_LoadInt(k));"
            else:
                typ = TYPES[kind]
                save = f"UMS_Save{typ}(k,{v});"
                load = f"{v}=UMS_Load{typ}(k);"
            if kind == "int" and f"uwDataint{j}" in windows:
                save, load = window_io(windows[f"uwDataint{j}"], v, save, load, checks, window_factories)
            lines += [
                "        if (save) { " + save + " }",
                "        else { " + load + " }",
                "    }",
            ]
    lines.append("}")
    io = galaxy("WaitIO")
    stage=""
    if any("int uwHandoffNew;" in worker for _,worker,_,_ in workers.values()):
        from .pending_ui import emit_staging, index_checks
        lines.insert(0, galaxy("WaitHandoff"))
        stage=emit_staging(staging or {},workers)
        checks.extend(index_checks(staging or {}, workers))
        if stage:
            # Inject the projected constructors only in the final expansion.
            # Localized captions and texture paths can contain @template names.
            lines.append("@handoffFactories")
            load="                UMSW_Fields(i,k,false);"
            if io.count(load)!=1:
                raise ValueError("Missing or repeated frame restoration site for staged UI")
            io=io.replace(load,load+"\n"+galaxy("StageHandoffLoad"))
        lines = [line.replace("uwSerial[i]+=1;", "uwSerial[i]+=1; uwHandoff[i]=0;") for line in lines]
        io = io.replace("    uwEpoch+=1;", "    UMSW_DiscardUnbound();\n    uwEpoch+=1;")
    from ..frontend.recovery_ast import panel_stamps
    parents = [owner for owner, (_,worker,_,_) in workers.items()
               if panel_stamps(worker)[0]]
    if parents:
        condition = any_of(f"uwOwner[i]=={owner}" for owner in parents)
        launch = "        if (uwPending[i]) { TriggerExecute(uwTrigger[i],false,false); }"
        if io.count(launch) != 1:
            raise ValueError("Expected one pending worker launch site")
        first = launch.replace("uwPending[i]",f"uwPending[i] && ({condition})")
        other = launch.replace("uwPending[i]",f"uwPending[i] && !({condition})")
        io=io.replace(launch,first+"\n        i+=1;\n    }\n    i=1;\n    while (i<=@capacity) {\n"+other)
    for j in range(1,widths.get("actor",0)+1):
        actors=any_of(f"uwOwner[i]=={owner}" for owner,n in by_kind["actor"] if n>=j)
        drop=galaxy("WaitActors").replace("@actorOwners",actors).replace("@actorIndex",str(j))
        io=io.replace("    uwEpoch+=1;",drop+"\n    uwEpoch+=1;")
    for j in reversed(range(1, widths.get("popup", 0) + 1)):
        owners = any_of(f"uwOwner[i]=={owner}" for owner,n in by_kind["popup"] if n>=j)
        drop = galaxy("WaitPopups").replace("@owners",owners).replace("@index",str(j))
        io = io.replace("    uwEpoch+=1;",drop+"\n    uwEpoch+=1;")
    if "motion" in widths:
        owners = any_of(f"uwOwner[i]=={owner}" for owner,_ in by_kind["motion"])
        drop = galaxy("WaitMotionDrop48").replace("@owners", owners)
        io = io.replace("    uwEpoch+=1;", drop+"\n    uwEpoch+=1;")
    if "image" in widths:
        owners = any_of(f"uwOwner[i]=={owner}" for owner,_ in by_kind["image"])
        registered = [owner for owner,_ in by_kind["image"]
                      if "UMSL47_DialogControlLastCreated(" in workers[owner][1]]
        if registered:
            tracked=any_of(f"uwOwner[i]=={owner}" for owner in registered)
            owners=f"({owners}) && (!({tracked}) || UMSL47_ImageLive(uwDataimage1[i]))"
        drop = galaxy("WaitImages").replace("@imageOwners",owners)
        io = io.replace("    uwEpoch+=1;",drop+"\n    uwEpoch+=1;")
    from .sequence_fades import stage_fades
    io = stage_fades(workers, io)
    if parents:
        from .sequence_vacancy import bind as bind_sequence_vacancy
        io = bind_sequence_vacancy(workers,io)
    if overlays:
        lines.append("@overlayFactories")
    safety = galaxy("WaitSafety")
    if screen:
        from .screen_wait import attach
        safety, io = attach(safety, io)
        lines.append("@screenFactory")
    lines.extend([safety, io, *install])
    for owner, (name, worker, count, counts) in workers.items():
        init = "" if name == f"uwMap[{owner}]" else f"uwMap[{owner}]={name}; "
        lines.append(f"    {init}uwLimit[{owner}]={count};")
    lines.append("}")
    countdown = any("UMSD_Start(" in entry[1] for entry in workers.values())
    real = countdown or "timer" in widths or any("uwReal[uwSlot]" in entry[1] for entry in workers.values())
    reject = [
        f'    if ({name}!=null && TriggerActiveCount({name})>0) {{ DataTableSetString(true,"UMS.Block","Unsafe handler {name}"); return false; }}'
        for name in sorted(set(unsafe))
    ]
    for owner, (_, worker, _, _) in workers.items():
        # A waiter for the next event must not attach twice if the event is already running.
        for handle in sorted(
            set(re.findall(r"(?m)^\s*TriggerWaitForTrigger\((\w+),", worker))
        ):
            reject.append(
                f'    if (uwParked[{owner}]>0 && ({handle}==null || TriggerActiveCount({handle})>0)) {{ DataTableSetString(true,"UMS.Block","Event already running or missing: {handle}"); return false; }}'
            )
    if observed:
        reject.append("    if (!UMSW_ObservedIdle()) { return false; }")
    film = any("UMS_FilmHandle(" in entry[1] for entry in workers.values())
    values = {
        "checkFilm": 'if (uwFilm[i]<0 || (uwFilm[i]>0 && UMS_FilmHandle(uwFilm[i])==c_cutsceneNone)) { DataTableSetString(true,"UMS.Block","Missing active movie "+k); return false; }'
        if film
        else "",
        "restoreFilm": 'if (uwFilm[i]>0 && UMS_FilmHandle(uwFilm[i])==c_cutsceneNone) { DataTableSetString(true,"UMS.Block","Missing restored movie "+k); return false; }'
        if film
        else "",
        "capacity": str(CAPACITY),
        "slots": str(CAPACITY + 1),
        "owners": str(MAX_OWNERS),
        "ownerSlots": str(MAX_OWNERS + 1),
        "schema": digest,
        "schemaMismatch": " && ".join(
            f'UMS_LoadString("UW18Schema")!="{value}"' for value in compatible
        ),
        "unsafe": "\n".join(reject),
        "refresh": "\n".join(
            f"    uwMap[{owner}]={handle};" for owner, handle in refresh
        ),
        "report": f'DataTableSetString(true,"UMS.WaitReport","Frames "+IntToString(uwStarted)+" / "+IntToString(uwRestored)+"   Pool {CAPACITY}   Unsafe sites {skipped}   Issues "+IntToString(uwOverflow));',
        "clockGlobals": f"timer uwClock;\nbool[{CAPACITY + 1}] uwReal;\nvoid UMSW_StartClock() {{ if (uwClock==null) {{ uwClock=TimerCreate(); TimerStart(uwClock,500000.0,false,c_timeReal); }} }}" if real else "",
        "ensureClock": "UMSW_StartClock();" if real else "",
        "clockPause": "TimerPause(uwClock,true);" if real else "",
        "clockReset": "uwReal[i]=false;" if real else "",
        "clockSleep": "if (uwReal[i]) { Wait(remaining,c_timeReal); } else { Wait(remaining,c_timeGame); }"
        if real
        else "Wait(remaining,c_timeGame);",
        "clockRemaining": (
            "if (uwReal[i]) { remaining=uwDeadline[i]-TimerGetElapsed(uwClock); } else "
            if real
            else ""
        )
        + "{ remaining=uwDeadline[i]-GameGetMissionTime(); }",
        "clockLoad": 'uwReal[i]=UMS_LoadBool(k+"rt");' if real else "",
        "clockThaw": "bool UMSW_Thaw(bool testConds,bool runActions) { if (runActions) { TimerPause(uwClock,false); } return true; }"
        if real
        else "",
        "clockStart": 'UMSW_StartClock(); UMSX_Bind(22,TriggerCreate("UMSW_Thaw"));'
        if real
        else "",
    }
    ai = any("uwAI[uwSlot]" in item[1] for item in workers.values())
    # Always persist both clock flags before choosing a single time basis.
    flags = []
    remaining = []
    if real:
        flags.append('UMS_SaveBool(k+"rt",uwReal[i]);')
        remaining.append("if (uwReal[i]) { left-=TimerGetElapsed(uwClock); } else ")
    if ai:
        flags.append('UMS_SaveBool(k+"ai",uwAI[i]);')
        remaining.insert(0,"if (uwAI[i]) { left-=AIGetTime(); } else ")
    if remaining:
        remaining.append("{ left-=GameGetMissionTime(); }")
    else:
        remaining.append("left-=GameGetMissionTime();")
    values["clockSave"] = " ".join(flags) + " if (!uwPending[i]) { " + "".join(remaining) + " }"
    if ai:
        values["clockGlobals"] += f"\nbool[{CAPACITY + 1}] uwAI;"
        values["clockReset"] += " uwAI[i]=false;"
        values["clockSleep"] = (
            "if (uwAI[i]) { Wait(remaining,c_timeAI); } else { "
            + values["clockSleep"]
            + " }"
        )
        values["clockRemaining"] = (
            "if (uwAI[i]) { remaining=uwDeadline[i]-AIGetTime(); } else "
            + values["clockRemaining"]
        )
        values["clockLoad"] += ' uwAI[i]=UMS_LoadBool(k+"ai");'
    if independent_clock:
        values["clockGlobals"] += "\n" + galaxy("WaitGameClock")
        values["clockPause"] += " if (uwGameClock!=null) { TimerPause(uwGameClock,true); }"
        for key in ("clockRemaining", "clockSave"):
            values[key] = values[key].replace("GameGetMissionTime()", "UMSW_GameNow()")
        resume = "if (uwGameClock!=null) { TimerPause(uwGameClock,false); }"
        if real:
            values["clockThaw"] = values["clockThaw"].replace("if (runActions) {", "if (runActions) { "+resume)
        else:
            values["clockThaw"] = "bool UMSW_Thaw(bool t,bool runActions) { if (runActions) { "+resume+" } return true; }"
            values["clockStart"] = 'UMSX_Bind(22,TriggerCreate("UMSW_Thaw"));'
        values["clockStart"] = "UMSW_GameNow(); "+values["clockStart"]
    template = "\n".join(lines)
    values.update(joinNumber="", joinClear="", joinPrepare="", joinReset="", joinSave="", joinLoad="", joinCheck="", joinValidate="")
    if joins:
        values.update(
            joinReset=" uwReturnBool[i]=0; uwChild[i]=null; uwParentId[i]=0;",
            joinSave='\n            if (uwChild[i]!=null) { UMS_SaveInt(k+"child",UMSW_ChildOwner(uwChild[i])); UMS_SaveInt(k+"ret",uwReturnBool[i]); UMS_SaveInt(k+"link",uwPosition[UMSW_LinkedSlot(i)]); }',
            joinLoad='\n                uwReturnBool[i]=UMS_LoadInt(k+"ret"); uwChild[i]=uwMap[UMS_LoadInt(k+"child")];\n                uwParentId[i]=0;\n                if (uwJoinedBy[i]>0) { uwParentId[i]=uwInvocation[uwJoinedBy[i]]; }',
            joinCheck="""
            if (uwChild[i]!=null && uwReturnBool[i]==0 && (UMSW_ChildOwner(uwChild[i])==0 || UMSW_LinkedSlot(i)==0 || uwTrigger[UMSW_LinkedSlot(i)]!=uwChild[i])) {
                DataTableSetString(true,"UMS.Block","Child is not a unique managed invocation #"+IntToString(owner));
                return false;
            }""",
            joinValidate='        if (!UMSW_ValidJoin(i,n,owner,step,UMS_LoadInt(k+"child"))) { return false; }\n',
        )
        tests = []
        for owner, (_, worker, _, _) in workers.items():
            step = None
            for line in worker.splitlines():
                if "uwSlot=UMSW_Park(" in line:
                    step = int(line.split("UMSW_Park(")[1].split(",")[1])
                if "UMSW_Call(uwSlot," in line:
                    tests.append(f"(owner=={owner} && step=={step})")
        template = template.replace("@joinSteps", any_of(tests))
        returning = [f"child=={owner}" for owner, (_,worker,_,_) in workers.items()
                     if "UMSW_ReturnBool(uwParent," in worker]
        template = template.replace("@booleanChildren", any_of(returning) if returning else "false")
        values.update(
            joinNumber="UMSW_NumberFrames();",
            joinClear="uwCalling=0;",
            joinPrepare="while (i<=n) { uwJoinedBy[i]=0; i+=1; } i=1;",
        )
    if countdown:
        links = []
        for owner,(name,worker,count,counts) in workers.items():
            aliases = re.findall(r"(\w+)\[udIndex\[(\w+)\]\]((?:\.\w+)*)\s*=\s*udWindow\[\2\]",worker)
            for base,var,tail in aliases:
                number = str(len(links)+1)
                path = base + "[udIndex[i]]" + tail
                links.append(galaxy("CountdownAlias").replace("@number",number).replace("@path",path))
                worker = re.sub(r"(UMSD_Bind\("+var+r",[^;]*)\);",r"\1,"+number+");",worker)
            workers[owner]=(name,worker,count,counts)
        values["bindingCode"] = galaxy("CountdownLink").replace("@links","\n".join(links))
        template = galaxy("Countdown") + "\n" + template
        values["unsafe"] = '    if (udOverflow) { DataTableSetString(true,"UMS.Block","Countdown capacity exceeded"); return false; }\n' + values["unsafe"]
        values["clockPause"] += " UMSD_Hold(true);"
        values["clockThaw"] = values["clockThaw"].replace("TimerPause(uwClock,false);", "TimerPause(uwClock,false); UMSD_Hold(false);")
        values["joinNumber"] += " UMSD_IO(true);"
        values["joinClear"] += " UMSD_IO(false);"
    if "timer" in widths:
        values["clockPause"] += " UMSW_HoldTimers(true);"
        values["clockThaw"] = values["clockThaw"].replace("TimerPause(uwClock,false);", "TimerPause(uwClock,false); UMSW_HoldTimers(false);")
    if cursors:
        check = cursors[0].replace("uwOwner[i]", "owner").replace("uwStep[i]", "step")
        condition = check.strip().removeprefix("if ").removesuffix(" {")
        validation = '    if (' + condition + ' && !UMS_LoadBool(k+"hasLoop")) { DataTableSetString(true,"UMS.Block","Missing loop cursor"); return false; }'
        template = template.replace("@joinValidate", validation+"\n@joinValidate")
    if overlays:
        from .overlay import emit_overlays
        values["overlayFactories"] = emit_overlays(overlays)
        values["clockStart"] += ' UMSX_Bind(21,TriggerCreate("UMSW48_PauseOverlays"));'
        values["clockStart"] += ' UMSX_Bind(22,TriggerCreate("UMSW48_ResumeOverlays"));'
        values["joinNumber"] += " if (!UMSW48_SaveOverlays()) { return false; }"
        values["joinClear"] += " if (!UMSW48_LoadOverlays()) { return false; }"
        values["joinPrepare"] += " if (!UMSW48_CheckOverlays()) { return false; }"
        for owner, (_, slot) in overlays.items():
            checks.append(f'        if (owner=={owner} && !UMSW48_ValidOverlayRef(k+"{slot}",owner)) {{ return false; }}')
    if checks:
        values["joinValidate"] += "\n".join(checks) + "\n"
    values["windowFactories"]="\n".join(window_factories.values())
    values["handoffFactories"]=stage
    if screen:
        values["screenFactory"]=screen
    runtime = re.sub(r"@(\w+)", lambda m: values[m[1]], template)
    from ..frontend.recovery_ast import verify_worker
    verify_worker(runtime)

    def entry(owner, worker):
        if not joins:
            return worker
        worker = worker.replace("    int uwSlot;", "    int uwSlot;\n    int uwParent;", 1)
        claim = f"    uwSlot=UMSW_Claim({owner});"
        worker = worker.replace(claim, claim + f"\n    uwParent=UMSW_Parent({workers[owner][0]},uwSlot);", 1)
        return re.sub(
            r"(?m)^([ \t]*)uwSlot=UMSW_Park\([^\n]+;",
            r"\g<0>\n\1if (uwSlot>0) { uwParentId[uwSlot]=uwParent; }",
            worker,
        )

    return "\n".join([runtime, *(entry(i, value[1]) for i, value in workers.items())])
