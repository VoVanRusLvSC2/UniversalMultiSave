"""Allocate typed slots for simultaneously parked handlers."""

import hashlib
import re

from .loop_cursor import any_of, cursor_fields
from ..source import TYPES
from ..templates import galaxy

CAPACITY = 512
MAX_OWNERS = 1024

CONTROL_INDEX = galaxy("ControlIndex")


def wait_schema(workers, joins):
    layout = "groups2:" if any(
        set(item[3]) & {"unitgroup", "playergroup"} for item in workers.values()
    ) else ""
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


def frame_io(workers, skipped, unsafe=(), install=(), refresh=(), observed=False, regions=()):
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
    digest = wait_schema(workers, joins)
    compatible = {digest: None, wait_schema(prior_workers(workers), joins): None}
    # 0.41 stored no native loop cursor. Accept its other frames, but never
    # resume a loop that cannot provide a saved iteration.
    if any(" // cursor " in w[1] for w in workers.values()):
        old = {o: (name, re.sub(r"(?m)^ +(?:uwLoop\[uwSlot\]=IntLoopCurrent\(\);|if \(uwPc>0\) \{ IntLoopBegin\(uwLoop\[uwSlot\],-?\d+\); \}) // cursor (?:\d+|resume)\n", "", code), n, widths)
               for o, (name, code, n, widths) in workers.items()}
        compatible[wait_schema(old, joins)] = None
        compatible[wait_schema(prior_workers(old), joins)] = None
    if joins:
        # Keep the optional join machinery out of maps with only timed waits.
        lines.insert(0, "trigger[@slots] uwChild;\nint[@slots] uwParentId;")
        lines.append(galaxy("WaitJoin"))
    if any("UMSW_LineTime(" in item[1] for item in workers.values()):
        lines.append(galaxy("WaitTransmission"))
    checks = []
    if "region" in widths:
        from .regions import region_runtime
        lines.append(region_runtime(regions))
    if "control" in widths:
        lines.append(CONTROL_INDEX)
    for kind, n in widths.items():
        for j in range(1, n + 1):
            lines.append(
                f"{'int' if kind in ('player', 'control', 'image') else kind}[@slots] uwData{kind}{j};"
            )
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
        for j in range(1, n + 1):
            v = f"uwData{kind}{j}[i]"
            cond = any_of(
                "uwOwner[i]==" + str(o) for o, m in by_kind[kind] if m >= j
            )
            lines += [f"    if ({cond}) {{", f'        k=key+"{kind}{j}";']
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
            elif kind == "point":
                typ = TYPES[kind]
                save = f"UMS_SaveBool(k,{v}!=null); if ({v}!=null) {{ UMS_Save{typ}(k,{v}); }}"
                load = f"if (UMS_LoadBool(k)) {{ {v}=UMS_Load{typ}(k); }} else {{ {v}=null; }}"
            elif kind == "datetime":
                from ..templates import datetime_io
                save, load = datetime_io(v)
            elif kind == "region":
                save = f"UMSW_SaveRegion(k,{v});"
                load = f"{v}=UMSW_LoadRegion(k);"
                owners = any_of(f"owner=={o}" for o, m in by_kind[kind] if m >= j)
                checks.append(f'        if (({owners}) && !UMSW_ValidRegion(UMS_LoadInt(k+"region{j}"))) {{ DataTableSetString(true,"UMS.Block","Invalid wait region "+k); return false; }}')
            elif kind == "trigger":
                save = f'if ({v}!=null) {{ if (TriggerFind(TriggerGetFunction({v}))!={v}) {{ DataTableSetString(true,"UMS.Block","Ambiguous trigger reference "+k); }} UMS_SaveString(k,TriggerGetFunction({v})); }}'
                load = f'{v}=null; if (UMS_LoadString(k)!="") {{ {v}=TriggerFind(UMS_LoadString(k)); if ({v}==null) {{ uwOwner[i]=0; }} }}'
            elif kind == "image":
                # Never store a temporary engine id across a match boundary.
                save = f"UMS_SaveBool(k,{v}>0);"
                load = f"{v}=0; if (!UMS_LoadBool(k)) {{ uwOwner[i]=0; }}"
            elif kind == "control":
                save = f'if (UMSW_Key({v})=="?") {{ DataTableSetString(true,"UMS.Block","Missing event control "+key); }} UMS_SaveString(k,UMSW_Key({v}));'
                load = f"{v}=UMSW_Button(UMS_LoadString(k)); if ({v}<0) {{ uwOwner[i]=0; }}"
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
            lines += [
                "        if (save) { " + save + " }",
                "        else { " + load + " }",
                "    }",
            ]
    lines.append("}")
    io = galaxy("WaitIO")
    if "image" in widths:
        owners = any_of(f"uwOwner[i]=={owner}" for owner,_ in by_kind["image"])
        drop = galaxy("WaitImages").replace("@imageOwners",owners)
        io = io.replace("    uwEpoch+=1;",drop+"\n    uwEpoch+=1;")
    lines.extend([galaxy("WaitSafety"), io, *install])
    for owner, (name, worker, count, counts) in workers.items():
        init = "" if name == f"uwMap[{owner}]" else f"uwMap[{owner}]={name}; "
        lines.append(f"    {init}uwLimit[{owner}]={count};")
    lines.append("}")
    countdown = any("UMSD_Start(" in entry[1] for entry in workers.values())
    real = countdown or any("uwReal[uwSlot]" in entry[1] for entry in workers.values())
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
    template = "\n".join(lines)
    values.update(joinNumber="", joinClear="", joinPrepare="", joinReset="", joinSave="", joinLoad="", joinCheck="", joinValidate="")
    if joins:
        values.update(
            joinReset=" uwChild[i]=null; uwParentId[i]=0;",
            joinSave='\n            if (uwChild[i]!=null) { UMS_SaveInt(k+"child",UMSW_ChildOwner(uwChild[i])); UMS_SaveInt(k+"link",uwPosition[UMSW_LinkedSlot(i)]); }',
            joinLoad='\n                uwChild[i]=uwMap[UMS_LoadInt(k+"child")];\n                uwParentId[i]=0;\n                if (uwJoinedBy[i]>0) { uwParentId[i]=uwInvocation[uwJoinedBy[i]]; }',
            joinCheck="""
            if (uwChild[i]!=null && (UMSW_ChildOwner(uwChild[i])==0 || UMSW_LinkedSlot(i)==0 || uwTrigger[UMSW_LinkedSlot(i)]!=uwChild[i])) {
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
    if cursors:
        check = cursors[0].replace("uwOwner[i]", "owner").replace("uwStep[i]", "step")
        condition = check.strip().removeprefix("if ").removesuffix(" {")
        validation = '    if (' + condition + ' && !UMS_LoadBool(k+"hasLoop")) { DataTableSetString(true,"UMS.Block","Missing loop cursor"); return false; }'
        template = template.replace("@joinValidate", validation+"\n@joinValidate")
    if checks:
        values["joinValidate"] += "\n".join(checks) + "\n"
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
