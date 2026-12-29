"""Inventory generated continuation functions in a packed, local test revision."""
import argparse
import re
from collections import Counter
import json
from pathlib import Path
import sys
import tempfile

sys.path.insert(0,str(Path(__file__).resolve().parents[1] / "src"))
from map_io.archive import stage_map
from ums_scenario.verification.archive_scripts import ArchiveScripts, component_tokens
from ums_scenario.verification.packed_tokens import PackedTokens, compact_script, matching_names
from ums_scenario.verification.doodad_actions import verify_doodad_actions
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.native import core
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key
from ums_scenario.analysis.actions import ACTION_IDS
if __package__:
    from .check_dialog_routes import (
        dialog_callbacks, verify_dialogs, widget_factories,
        verify_claims, verify_factories, verify_click_index,
        verify_shared_ui, verify_stock_panels,
    )
    from .check_control_routes import (
        verify_control_copies, verify_startup_ui, verify_child_state,
    )
    from .check_player_images import verify_player_images
    from .check_choices import verify_choices
    from .check_circle_events import verify_circles
    from .check_window_presets import verify_presets
    from .check_unit_events import game_source
    from .check_panel_owners import verify_panels
    from .check_scalar_widgets import migrated_claims, scalar_widgets, verify_widget_preflight, verify_scalar_widgets, verify_source_claims, verify_inherited_labels, verify_image_pairs
else:
    from check_dialog_routes import (
        dialog_callbacks, verify_dialogs, widget_factories,
        verify_claims, verify_factories, verify_click_index,
        verify_shared_ui, verify_stock_panels,
    )
    from check_control_routes import (
        verify_control_copies, verify_startup_ui, verify_child_state,
    )
    from check_player_images import verify_player_images
    from check_choices import verify_choices
    from check_circle_events import verify_circles
    from check_window_presets import verify_presets
    from check_unit_events import game_source
    from check_panel_owners import verify_panels
    from check_scalar_widgets import migrated_claims, scalar_widgets, verify_widget_preflight, verify_scalar_widgets, verify_source_claims, verify_inherited_labels, verify_image_pairs


def verify_library_dispatches(stream, ends, rows):
    """Match map start/stop sites and the resume host of each adopted callback."""
    requested = {}
    for row in rows:
        if not row.startswith("LibraryDispatch\t"):
            continue
        _, steps, handle, detail = row.split("\t", 3)
        info = re.fullmatch(r"owner (\d+), (\d+) starts, (\d+) stops, .*", detail)
        if not info or handle in requested or not int(steps):
            raise ValueError(f"Bad library dispatch claim {handle}")
        owner, starts, stops = info.groups()
        requested[handle] = (owner, int(steps), int(starts), int(stops))
    if not requested:
        return 0
    hosts = {"UMSW_Library"+v[0]: k for k,v in requested.items()}
    if len(hosts) != len(requested):
        raise ValueError("Shared library dispatch slot")
    words = [token.text for token in stream]
    bodies = {}
    actual = Counter()
    for i, name in enumerate(words):
        if name in requested and words[i-2:i] in (["TriggerExecute","("],["TriggerStop","("],
                                                 ["UMSX_TriggerStop","("]):
            raise ValueError(f"Unconverted library call {name}")
        if name in hosts:
            if words[i-2:i] == ["TriggerExecute","("]:
                actual[hosts[name],"start"] += 1
            if words[i-2:i] in (["TriggerStop","("],["UMSX_TriggerStop","("]):
                actual[hosts[name],"stop"] += 1
        if not name.startswith("UMSW_") or words[i+1:i+2]!=["("]:
            continue
        head = ends[i+1]+1
        if words[head:head+1]==["{"]:
            if name in bodies:
                raise ValueError(f"Duplicate library runtime function {name}")
            bodies[name] = "".join(words[head+1:ends[head]])
    for handle, (owner, steps, starts, stops) in requested.items():
        host = "UMSW_Library"+owner
        entry = "UMSW_LibraryEntry"+owner
        slot = f"uwMap[{owner}]"
        install = bodies.get("UMSW_Install","")
        factory = bodies.get(host,"")
        worker = bodies.get("UMSW_Run"+owner,"")
        if (actual[handle,"start"]!=starts or actual[handle,"stop"]!=stops or not starts
                or install.count(host+"();")!=1 or f"uwLimit[{owner}]={steps};" not in install
                or factory.count(f'if({slot}==null){{{slot}=TriggerCreate("{entry}");')!=1
                or f"TriggerEnable({slot},TriggerIsEnabled({handle}))" not in factory
                or f"return{slot};" not in factory
                or f"returnUMSW_Run{owner}();" not in bodies.get(entry,"")
                or f"UMSW_Claim({owner})" not in worker
                or any(f"UMSW_Park({owner},{pc},uwDelay,{slot})" not in worker
                       for pc in range(1,steps+1))):
            raise ValueError(f"Incomplete library dispatch {handle}")
    for row in rows:
        if row.startswith("LibraryClockRead\t"):
            _, _, field, owner = row.split("\t")
            if (owner not in {"UMSW_Run"+v[0] for v in requested.values()}
                    or f"UMSX_TimerGetElapsed({field})" not in bodies.get(owner, "")
                    or any(words[j:j+4] == ["TimerGetElapsed", "(", field, ")"]
                           for j,word in enumerate(words) if word=="TimerGetElapsed")):
                raise ValueError(f"Incomplete clock handover {field}")
    return len(requested)


def verify_private_workers(stream, ends, claims):
    """Require the precreated handle, exact owner slot and both callback guards."""
    if not claims:
        return
    by_handle = {h:(cb,slot) for h,cb,slot in claims}
    slots = [slot for _,_,slot in claims if slot is not None]
    if len(by_handle)!=len(claims) or len(set(slots))!=len(slots):
        raise ValueError("Duplicate worker trigger claim")
    words = [token.text for token in stream]
    found = Counter()
    function = ""
    end = -1
    for i, word in enumerate(words):
        if i >= end:
            function = ""
        if not function and words[i+1:i+2]==["("] and words[ends[i+1]+1:ends[i+1]+2]==["{"]:
            function = word
            end = ends[ends[i+1]+1]
        if word not in by_handle:
            continue
        cb,slot = by_handle[word]
        if slot is None and function=="UMS_AutoRefresh":
            if words[i-7:i]==["if","(",word,"==","null",")","{"] and words[i+1:i+7]==["=","TriggerCreate","(",f'"{cb}"',")",";"]:
                found[word,"create"]+=1
                found[word,"bind"]+=1
        elif slot is not None and function=="UMSW_Install":
            if words[i+1:i+7]==["=","TriggerCreate","(",f'"{cb}"',")",";"]:
                found[word,"create"]+=1
            if words[i-5:i]==["uwMap","[",slot,"]","="] and found[word,"create"]==1:
                found[word,"bind"]+=1
        if words[i-2:i]==["TriggerGetFunction","("] and words[i+1:i+4]==[")","!=",f'"{cb}"']:
            found[word,function]+=1
        if words[i-4:i-2]==["UMS_RegisterTrigger","("] and words[i-1]==",":
            if slot is not None or (function=="UMS_AutoRefresh" and found[word,"create"]==1):
                found[word,"register"]+=1
    for h in by_handle:
        for phase in ("create","bind","register","UMS_AutoSave","UMS_AutoRestore"):
            if found[h,phase]!=1:
                raise ValueError(f"Expected one {phase} for private worker {h}")


def verify_board_releases(stream, ends, rows):
    """Check that the packed script retires the exact cell it destroys."""
    fields = {r.split("\t")[2] for r in rows if r.startswith("Supported\tint\t")
              and "\tPrivate board slot." in r}
    tracked = {r.split("\t")[2] for r in rows if r.startswith("BoardRelease50\tint\t")}
    if not tracked:
        return
    if not tracked <= fields:
        raise ValueError("Unverified board family")
    remaining = set(tracked)
    for i, token in enumerate(stream):
        if token.text not in ("BoardDestroy", "UMSX_BoardDestroy") or i+1 not in ends:
            continue
        end = ends[i+1]
        args = tuple(t.text for t in stream[i+2:end])
        if not args:
            continue
        path = args[0] + ("[i0]" if len(args)>1 else "")
        if path not in tracked:
            continue
        expected = (";", *args, "=", "0", ";")
        if token.text != "UMSX_BoardDestroy" or tuple(
                t.text for t in stream[end+1:end+1+len(expected)]) != expected:
            raise ValueError(f"Stale scoreboard reference after destruction of {path}")
        remaining.discard(path)
    if remaining:
        raise ValueError(f"Missing scoreboard releases for {sorted(remaining)}")


def verify_startup_bindings(stream, ends, rows):
    """Match the callback and indexed timer operands in each generated phase."""
    from ums_scenario.verification.window_records import verify_windows
    verify_windows(stream, ends, rows, packed=True)
    from ums_scenario.verification.timer_filters import verify_timer_filters
    verify_timer_filters(stream, ends, rows)
    from ums_scenario.verification.key_inputs import verify as verify_key_inputs
    verify_key_inputs(stream, ends, rows)
    from ums_scenario.verification.named_inputs import verify as verify_named_inputs
    verify_named_inputs(stream, ends, rows)
    from ums_scenario.verification.screen_wait import verify as verify_screen_wait
    verify_screen_wait(stream, ends, rows, packed=True)
    from ums_scenario.verification.builder_surfaces import verify as verify_builder_surfaces
    verify_builder_surfaces(stream, ends, rows, packed_script=True)
    from ums_scenario.verification.objective_members import verify as verify_objectives
    verify_objectives(stream, rows)
    required = Counter()
    for row in rows:
        if not row.startswith("Supported\t"):
            continue
        _,kind,path,reason = row.split("\t",3)
        if kind=="trigger" and reason.startswith("Single startup binding "):
            cb=reason.split("binding ",1)[1].split(",",1)[0]
            for phase in ("Save","Restore"):
                required[phase,"TriggerGetFunction",(path,),('"'+cb+'"',)]+=1
        if kind=="int" and reason.startswith("Private board slot."):
            for phase,flag in (("Save","true"),("Restore","false")):
                operand = tuple(t.text for t in tokens(path))
                required[phase,"UMSX_PrivateBoard47",("k",",",*operand,",",flag),()]+=1
                required[phase,"UMSX_BoardIO",(flag,),()]=1
        if kind=="TimerWindow" and reason.startswith("Private countdown window."):
            owner=reason.split()[-1]
            for phase,flag in (("Save","true"),("Restore","false")):
                required[phase,"UMSX_PrivateWindow47",("k",",",path,",",owner,",",flag),()]+=1
                required[phase,"UMS_WindowState",("k",",",path,",",flag),()]+=1
        if kind=="timer" and reason.startswith(("Startup timer array.", "Single startup timer.", "Private countdown timer.")):
            operand=tuple(t.text for t in tokens(path))
            if reason.startswith("Private countdown timer."):
                required["PrepareFields","UMSX_RetirePrivateTimer",operand,()]+=1
            for phase,flag in (("Save","true"),("PrepareFields","false")):
                required[phase,"UMSX_Timer",("k",",",*operand,",",flag),()]+=1
            for phase in ("Save","Restore"):
                required[phase,"UMSX_TimerGetDuration",operand,()]+=1
    if not required:
        return
    for i,token in enumerate(stream[:-3]):
        if token.text not in ("UMS_AutoSave","UMS_AutoRestore","UMS_AutoPrepareFields"):
            continue
        if stream[i+1].text!="(":
            continue
        body=ends[i+1]+1
        if body>=len(stream) or stream[body].text!="{":
            continue
        phase=token.text.removeprefix("UMS_Auto")
        for j in range(body+1,ends[body]):
            fn=stream[j].text
            if fn not in ("UMSX_PrivateBoard47","UMSX_BoardIO","UMSX_PrivateWindow47","UMS_WindowState","TriggerGetFunction","UMSX_Timer","UMSX_TimerGetDuration","UMSX_RetirePrivateTimer") or stream[j+1].text!="(":
                continue
            end=ends[j+1]
            args=tuple(t.text for t in stream[j+2:end])
            result=()
            if fn=="TriggerGetFunction":
                if stream[end+1].text!="!=":
                    continue
                result=(stream[end+2].text,)
            required[phase,fn,args,result]-=1
    missing=+required
    if missing:
        raise ValueError(f"Missing startup binding verification {next(iter(missing))}")


def verify_marker_state(stream, ends, rows, *, packed_script=False):
    """Match both generated lifecycle functions to the same stable marker IDs."""
    import hashlib
    fields=[r.split("\t")[2] for r in rows if r.startswith("PersistentMarker\tPing\t")]
    from ums_scenario.source import shape
    from ums_scenario.templates import galaxy
    checked={shape(r.split("\t")[2]) for r in rows if r.startswith("Supported\tPing\t")
             and "\tChecked permanent marker " in r}
    clocks={}
    for row in rows:
        if not row.startswith("MarkerClock50\t"):
            continue
        _,kind,field,number,span=row.split("\t")
        if (kind!="Ping" or field not in fields or field in clocks or number!=str(len(clocks)+1)
                or not re.fullmatch(r"[0-9]+(?:\.[0-9]+)?",span) or not 0<float(span)<524288):
            raise ValueError(f"Bad marker clock {field}")
        clocks[field]=(int(number),span)
    from ums_scenario.verification.marker_series import series
    histories=series(rows,clocks,stream,ends)
    if clocks or matching_names(stream, "UMSP50_Arm"):
        from ums_scenario.compiler.marker_clocks import render
        packed=compact_script(stream)
        if sum(t.text.startswith("UMSP50_Arm") for t in stream)!=3*len(clocks):
            raise ValueError("Unreported marker clock")
        for field,spec in clocks.items():
            n,span=spec
            publication=(f"returnUMSP50_Arm{n}(id,span);" if field in histories else
                         f"{field}=UMSP50_Arm{n}(PingLastCreated(),{span});")
            for snippet in (render("MarkerClock50",field,spec),render("MarkerClockRestore50",field,spec),
                            publication,f"if(!UMSP50_Record{n}())"):
                if packed.count("".join(t.text for t in tokens(snippet)))!=1:
                    raise ValueError(f"Missing marker clock proof {field}")
    if checked - {shape(f) for f in fields}:
        raise ValueError("Missing checked marker family")
    if not fields:
        return
    if len(set(fields))!=len(fields):
        raise ValueError("Duplicate persistent marker")
    if packed_script:
        from ums_scenario.verification.marker_series import verify_preflight
        verify_preflight(stream, fields, {**clocks, **histories})
    phases={"UMSR_SavePings":"true","UMSR_LoadPings":"false"}
    seen=Counter()
    for i,t in enumerate(stream[:-4]):
        if t.text not in phases or not i or stream[i-1].text!="void" or stream[i+3].text!="{":
            continue
        mode=phases[t.text]
        seen[mode]+=1
        body=stream[i+4:ends[i+3]]
        if mode=="true" and 'UMS_SaveBool("MarkerTiming50",true);' not in "".join(tok.text for tok in body):
            raise ValueError("Missing marker timing contract")
        if any(tok.text=="PingLastCreated" for tok in body):
            raise ValueError("Unverified last-created marker in "+t.text)
        # Compare lexical tokens to avoid matching comments or quoted code.
        actual=tuple(tok.text for tok in body)
        pos=0
        for field in fields:
            key="Marker"+hashlib.sha256(field.encode()).hexdigest()[:16]
            if mode=="true":
                steps=[f'UMS_SaveBool("{key}Live",{field}>0)',
                       f'UMS_SaveBool("{key}Attached",PingGetUnit({field})!=null)']
            else:
                steps=[f'UMS_LoadBool("{key}Live")',f'UMS_LoadUnit("{key}")',
                       f'UMS_LoadBool("{key}Attached")',f'umsrPrevious={field};',
                       f'{field}=PingCreate(',f'{field}=umsrPrevious;']
            if mode=="true" and field in clocks:
                steps=[render("MarkerClockSave50",field,clocks[field])]
            else:
                steps.append(f'UMS_PingState("{key}",{field},{mode})')
            if mode=="false":
                steps.append(f'PingGetDuration({field})!=UMS_LoadReal("{key}Duration")')
                if field in clocks:
                    steps.append(render("MarkerClockRestore50",field,clocks[field]))
                    steps.append(galaxy("CheckFreeMarker").replace("@field",field).replace("@key",key)
                                 .replace("Persistent marker mismatch","Timed marker mismatch"))
                if shape(field) in checked:
                    steps.append(galaxy("CheckFreeMarker").replace("@field",field).replace("@key",key))
                steps.extend([
                              f'PingGetUnit({field})!=umsrTarget',f'PingIsVisible({field})!=UMS_LoadBool("{key}")',
                              f'PingDestroy({field});{field}=0;'])
            for step in steps:
                prefix=tuple(tok.text for tok in tokens(step))
                while pos<len(actual) and actual[pos:pos+len(prefix)]!=prefix:
                    pos+=1
                if pos==len(actual):
                    raise ValueError(f"Incomplete {t.text} for {field} at {step}")
                pos+=len(prefix)
        if actual.count("UMS_PingState")!=len(fields):
            raise ValueError("Unexpected marker state count in "+t.text)
    if seen!=Counter({"true":1,"false":1}):
        raise ValueError("Incomplete persistent marker functions")


def verify_player_bindings(stream, ends, rows):
    return _verify_registrations(stream, ends, rows, False)


def verify_region_bindings(stream, ends, rows):
    return _verify_registrations(stream, ends, rows, True)


def _verified_shape_wrappers(stream, ends):
    """Accept only the shipped vision constructors, including their identity tagger."""
    from ums_scenario.templates import galaxy
    names = {"UMSR47_Tag", "UMSR47_RegionCircle", "UMSR47_RegionRect"}

    def definitions(items, close):
        bodies = {name: [] for name in names}
        for i, t in enumerate(items[:-2]):
            if t.text not in bodies or not i or items[i-1].text != "region" or items[i+1].text != "(":
                continue
            start = close[i+1]+1
            if start < len(items) and items[start].text == "{":
                bodies[t.text].append([v.text for v in items[i-1:close[start]+1]])
        return bodies

    template = list(tokens(galaxy("VisionOwners")))
    expected = definitions(template, pairs(template))
    actual = definitions(stream, ends)
    valid = {name for name in names if len(expected[name]) == 1 and actual[name] == expected[name]}
    return valid - {"UMSR47_Tag"} if "UMSR47_Tag" in valid else set()


def _verify_registrations(stream, ends, rows, regions):
    """Match registration order, selectors, bank keys and preflight to the same trigger."""
    report = "EventRegionBinding" if regions else "PlayerBinding"
    snapshot = "UMSX_EventRegionSnapshot" if regions else "UMSX_PlayerEventSnapshot"
    label = "region event" if regions else "player event"
    claims = {}
    seen = Counter()
    for line in rows:
        if not line.startswith(report+"\t"):
            continue
        _, field, callback, *sites = line.split("\t")
        if field in claims:
            raise ValueError(f"Duplicate {label} binding {field}")
        claims[field] = (callback, [sites] if regions else [entry.split(",") for entry in sites[0].split(";")])
    if not claims:
        return 0
    wrappers = _verified_shape_wrappers(stream, ends) if regions else set()
    for i, t in enumerate(stream[:-4]):
        if stream[i+1].text!="(":
            continue
        if t.text.removeprefix("UMSX_").startswith("TriggerAddEvent"):
            field = stream[i+2].text
            if field not in claims:
                continue
            order = seen[field, "event"]
            if order>=len(claims[field][1]):
                raise ValueError(f"Unexpected {label} {field}")
            actual = [v.text for v in stream[i+2:ends[i+1]]]
            if regions:
                shape, entering = claims[field][1][order]
                kind = "TriggerAddEventUnitRegion"
                expected = [v.text for v in tokens(field+",null,"+shape+","+entering)]
                if len(actual)>4 and actual[4] in wrappers and actual[4]=="UMSR47_"+expected[4]:
                    expected[4] = actual[4]
            else:
                kind, group, slot = claims[field][1][order]
                expected = [v.text for v in tokens(field+",PlayerGroupPlayer("+group+","+slot+"),")]
                if kind=="TriggerAddEventDialogControl":
                    expected.extend(["c_invalidDialogControlId",","])
                # Only a single literal or immutable event/property constant may follow.
                if len(actual)!=len(expected)+1:
                    raise ValueError(f"Unexpected {label} arguments {field}")
                actual = actual[:-1]
            if t.text!="UMSX_"+kind or actual!=expected:
                raise ValueError(f"Wrong {label} selector {field}")
            seen[field, "event"]+=1
        if t.text not in ("UMS_AutoSave","UMS_AutoCheckFields"):
            continue
        body = ends[i+1]+1
        if stream[body].text!="{":
            continue
        local = stream[body+2].text if stream[body+1].text=="string" else "k"
        key = None
        mode = "true" if t.text=="UMS_AutoSave" else "false"
        for j in range(body+1,ends[body]):
            if stream[j].text==local and stream[j+1].text=="=":
                key = stream[j+2].text if stream[j+3].text==";" else None
            if stream[j].text!=snapshot or stream[j+1].text!="(":
                continue
            args = [v.text for v in stream[j+2:ends[j+1]]]
            field = args[2] if len(args)>2 else ""
            if field not in claims:
                raise ValueError(f"Unknown {label} snapshot {field}")
            callback, sites = claims[field]
            count = [] if regions else [str(len(sites)),","]
            if (key!='"'+binding_key(field,"trigger")+'"' or
                args!=[local,",",field,",",'"'+callback+'"',",",*count,mode]):
                raise ValueError(f"Incorrect {label} binding {field}")
            seen[field,mode]+=1
    for field, (_, sites) in claims.items():
        if seen[field,"event"]!=len(sites) or seen[field,"true"]!=1 or seen[field,"false"]!=1:
            raise ValueError(f"Missing or repeated {label} capture or verification {field}")
    return sum(len(sites) for _,sites in claims.values())


def verify_range_bindings(stream, ends, rows):
    """Match each observed startup center to the actual packed call and checkpoint keys."""
    import hashlib
    claimed = {}
    for row in rows:
        if row.startswith("RangePointBinding\t"):
            _,field,callback,uid=row.split("\t")
            if field in claimed:
                raise ValueError("Duplicate range owner "+field)
            claimed[field]=(callback,uid.split(","))
    if not claimed:
        return
    seen=Counter()
    keys={}
    for field,(callback,uid) in claimed.items():
        key='"A'+hashlib.sha256((field+"trigger").encode()).hexdigest()[:16]+'"'
        keys[key]=(field,'"'+callback+'"')
    for i,t in enumerate(stream[:-4]):
        if t.text in ("TriggerAddEventUnitRangePoint","UMSX_TriggerAddEventUnitRangePoint") and stream[i+1].text=="(":
            field=stream[i+2].text
            if field not in claimed:
                continue
            args=[v.text for v in stream[i+2:ends[i+1]]]
            slot=seen[field,"event"]
            if slot>=len(claimed[field][1]):
                raise ValueError("Repeated range subscription "+field)
            uid=claimed[field][1][slot]
            if (t.text!="UMSX_TriggerAddEventUnitRangePoint" or args[:4]!=[field,",","null",","] or
                not any(args[j:j+6]==["UnitGetPosition","(",f,"(",uid,")"]
                        for f in ("UMS_Placed","UnitFromId") for j in range(len(args)))):
                raise ValueError("Wrong range subscription "+field)
            seen[field,"event"]+=1
        if t.text not in ("UMS_AutoSave","UMS_AutoCheckFields") or stream[i+1].text!="(":
            continue
        body=ends[i+1]+1
        if stream[body].text!="{":
            continue
        key=None
        for j in range(body+1,ends[body]):
            if stream[j].text=="k" and stream[j+1].text=="=":
                key=stream[j+2].text
            if key not in keys:
                continue
            field,token=keys[key]
            if stream[j].text=="UMSX_RangeSnapshot" and stream[j+1].text=="(":
                save=t.text=="UMS_AutoSave"
                expected=["k",",",token,",",str(len(claimed[field][1])),",","true" if save else "false"]
                if [v.text for v in stream[j+2:ends[j+1]]]==expected:
                    seen[field,"save" if save else "check"]+=1
    for field in claimed:
        for phase in ("event","save","check"):
            if seen[field,phase]!=(len(claimed[field][1]) if phase=="event" else 1):
                raise ValueError("Missing or repeated range "+phase+" "+field)


def journal_sites(stream, ends):
    """Report unobserved map actions independently of calls in UMS internals."""
    # Follow the same UI adapter inventory as both script and XML lowering.
    # This is call coverage only. It never certifies a property round trip.
    names={name:"UMSX_"+name for name in ACTION_IDS if "Dialog" in name}
    names.update({"DialogControlFadeTransparency":"UMSX_Fade",
           "DialogControlAddItem":"UMSX_AddItem",
           "DialogControlRemoveItem":"UMSX_RemoveItem",
           "DialogControlRemoveAllItems":"UMSX_RemoveAllItems"})
    adapters={**{"UMSX_"+k:k for k in names}, **{v:k for k,v in names.items()}}
    film_calls={
        ("UMS_FilmOverlay","DialogControlCreate"):("uwFilmDialog",",","c_triggerControlTypeCutscene"),
        ("UMS_FilmOverlay","DialogControlSetFullDialog"):("control",",","viewers",",","true"),
        ("UMS_FilmOverlay","libNtve_gf_SetDialogItemRenderType"):("control",",","c_triggerRenderTypeHDR",",","viewers"),
        ("UMS_FilmOverlay","DialogDestroy"):("uwFilmDialog",),
        ("UMS_FilmRelease","DialogDestroy"):("uwFilmDialog",),
    }
    captured, raw, overlay=Counter(),Counter(),Counter()
    end=-1
    owner=""
    for i,t in enumerate(stream[:-2]):
        if t.kind!="name" or stream[i+1].text!="(":
            continue
        if i>end:
            after=ends[i+1]+1
            if after<len(stream) and stream[after].text=="{":
                end=ends[after]
                owner=t.text
            continue
        if owner.startswith(("UMSX_","libA55E0401_")):
            continue
        expected=film_calls.get((owner,t.text))
        if expected and tuple(token.text for token in stream[i+2:ends[i+1]])==expected:
            overlay[t.text]+=1
        elif t.text in names:
            raw[t.text]+=1
        elif t.text in adapters:
            captured[adapters[t.text]]+=1
    result=dict(observed=dict(captured),raw=dict(raw))
    if overlay:
        result["filmOverlay"]=dict(overlay)
    return result


def verify_startup_regions(stream, ends, rows, manifest=None):
    """Check both directions of the generated dispatch against the packed map."""
    claims=[line.split("\t")[2] for line in rows if line.startswith(("Supported\tregion\t","Partial\tregion\t"))
            and ("\tStartup identity," in line or "\tOrdered shared registration" in line or "\tOwned union." in line)]
    if not claims:
        return 0
    tables={}
    for i,t in enumerate(stream[:-2]):
        if t.text not in {"UMSF47_RegionValue","UMSW_RegionValue","UMSF47_FindPlaced","UMSW_FindPlaced"}:
            continue
        if stream[i+1].text!="(":
            continue
        start=ends[i+1]+1
        if start>=len(stream) or stream[start].text!="{":
            continue
        if t.text in tables:
            raise ValueError(f"Duplicate startup region dispatcher {t.text}")
        table=tables[t.text]={}
        for j in range(start+1,ends[start]):
            if stream[j].text!="if" or stream[j+1].text!="(":
                continue
            close=ends[j+1]
            if [x.text for x in stream[close+1:close+3]]!=["{","return"]:
                continue
            finish=ends[close+1]
            if stream[j+3].text!="==" or stream[finish-1].text!=";":
                continue
            left="".join(x.text for x in stream[j+4:close])
            right="".join(x.text for x in stream[close+3:finish-1])
            if left in table:
                raise ValueError(f"Duplicate region case {left}")
            table[left]=right
    from ums_scenario.verification.region_batches import expand_region_claims
    claims=expand_region_claims(rows,claims)
    used={str(i+2) for i in manifest or ()}
    for path in claims:
        key=tables.get("UMSF47_FindPlaced",{}).get(path,"")
        if not key.isdecimal() or not 1<int(key)<=2147483647 or key in used:
            raise ValueError(f"Invalid startup region key for {path}")
        used.add(key)
        for prefix in ("UMSF47_", "UMSW_"):
            if prefix=="UMSW_" and not any(k.startswith(prefix) for k in tables):
                continue
            if (tables.get(prefix+"RegionValue",{}).get(key)!=path or
                    tables.get(prefix+"FindPlaced",{}).get(path)!=key):
                raise ValueError(f"Inconsistent startup region key for {path} in {prefix}")
    return len(claims)


def verify_staged_ui(stream,ends):
    """Match the actual resume PCs to their constructors and pre-commit route."""
    take="uwHandoffNew=uwHandoff[uwSlot];"
    if not any(t.text=="UMSW_StageUI" or t.text=="uwHandoffNew" for t in stream):
        return 0
    import re
    bodies={}
    for i,t in enumerate(stream[:-4]):
        if t.text!="bool" or stream[i+2].text!="(":
            continue
        name=stream[i+1].text
        if not (name.startswith(("UMSW_Run","UMSW_StageUI")) or name=="UMSW_Load"):
            continue
        start=ends[i+2]+1
        if stream[start].text!="{":
            continue
        if name in bodies:
            raise ValueError(f"Duplicate UI dispatch function {name}")
        # Ignore literal contents, including UI captions that resemble code.
        bodies[name]="".join(x.text if x.kind!="string" else '""' for x in stream[start+1:ends[start]])
    expected=Counter()
    for name,body in bodies.items():
        if not name.startswith("UMSW_Run") or take not in body:
            continue
        owner=name[len("UMSW_Run"):]
        steps=re.findall(r"if\(uwPc==(\d+)\)\{uwHandoffNew=uwHandoff\[uwSlot\];uwHandoff\[uwSlot\]=0;",body)
        if len(steps)!=body.count(take):
            raise ValueError(f"Invalid staged UI consumption in {name}")
        expected.update((owner,step) for step in steps)
    if not expected and "UMSW_StageUI" not in bodies:
        return 0
    load=bodies.get("UMSW_Load","")
    if "UMSW_Fields(i,k,false);if(uwOwner[i]>0&&!UMSW_StageUI(i,owner,step)){UMSW_DiscardUnbound();" not in load:
        raise ValueError("Missing pre-commit UI reconstruction or cleanup")
    actual=Counter()
    for name,body in bodies.items():
        owner=name.removeprefix("UMSW_StageUI")
        if not owner.isdecimal():
            continue
        route=f"if(owner=={owner}){{return{name}(i,step);}}"
        if bodies.get("UMSW_StageUI","").count(route)!=1:
            raise ValueError(f"Missing UI factory route for {name}")
        steps=re.findall(r"if\(step==(\d+)\)\{",body)
        if (len(steps)!=body.count("uwHandoff[i]=") or
                len(steps)!=body.count("returnuwHandoff[i]>0;")):
            raise ValueError(f"Missing UI creation check in {name}")
        actual.update((owner,step) for step in steps)
    if not expected or actual!=expected or any(v!=1 for v in expected.values()):
        raise ValueError("Mismatch between staged UI and worker resume sites")
    return len(actual)


def verify_region_motion(stream, ends, rows, manifest=None):
    """Match encoded slots to actual editor IDs and all three lifecycle hooks."""
    claims = [line.split("\t") for line in rows if line.startswith("PlacedMotion\t")]
    if not claims:
        return 0
    if len(claims)!=1 or len(claims[0])<3 or claims[0][1]!="region":
        raise ValueError("Malformed placed region inventory")
    count=int(claims[0][2])
    if count<=0 or (manifest is not None and count>len(manifest)):
        raise ValueError("Invalid placed region count")
    ids=[]
    calls=[]
    owner=""
    end=-1
    definitions=0
    for i, t in enumerate(stream[:-2]):
        if t.kind!="name" or stream[i+1].text!="(":
            continue
        after=ends[i+1]+1
        if after>=len(stream):
            continue
        if i>end and stream[after].text=="{":
            owner=t.text
            end=ends[after]
            if owner=="UMSF47_MotionId":
                definitions+=1
                cursor=after+1
                while cursor<end and stream[cursor].text=="if":
                    block=[x.text for x in stream[cursor:cursor+13]]
                    if len(block)!=13 or block[:4]!=["if","(","slot","<="] or block[5:10]!=[")","{","return","slot","+"] or block[11:]!=[";","}"]:
                        raise ValueError("Malformed placed region ID range")
                    last,delta=int(block[4]),int(block[10])
                    if not len(ids)<=last<count:
                        raise ValueError("Invalid placed region interval")
                    ids.extend(slot+delta for slot in range(len(ids),last+1))
                    cursor+=13
        elif i<end and t.text=="UMSF47_RegionMotion":
            calls.append((owner,"".join(x.text for x in stream[i+2:after-1])))
    required=[("UMS_AutoSave","0"),("UMS_AutoCheckFields","1"),("UMS_AutoRestore","2")]
    if definitions!=1 or len(ids)!=count or ids!=sorted(set(ids)) or sorted(calls)!=sorted(required):
        raise ValueError("Placed region projection or lifecycle mismatch")
    if manifest is not None and not set(ids).issubset(manifest):
        raise ValueError("Placed region missing from packaged Regions")
    return count


def verify_capture_routes(stream, ends, rows):
    """Match published wait and capture claims to the final packed functions."""
    expected = {"LastUnitContinuation":set(), "SkipContinuation":set()}
    probes = []
    user_fields = []
    phases = {"UMS_AutoSave":"0","UMS_AutoCheckFields":"1","UMS_AutoRestore":"2"}
    routes = {name:Counter() for name in phases}
    for line in rows:
        kind, _, rest = line.partition("\t")
        if kind in expected:
            expected[kind].add("UMSW_Run"+rest.partition("\t")[0])
        if kind == "CatalogProbe":
            probes.append(int(rest.partition("\t")[0]))
        if kind == "UserDataField":
            codec, target, _ = rest.split("\t",2)
            user_fields.append(("UMSD47_"+codec, f'"UD47.{len(user_fields)}."', target))
    if not any(expected.values()) and not probes and not user_fields:
        return {}
    prime = set()
    stores = {}
    seen = {key:set() for key in expected}
    for i, t in enumerate(stream[:-4]):
        if t.text not in ("void","bool") or stream[i+2].text!="(":
            continue
        name=stream[i+1].text
        brace=ends[i+2]+1
        if stream[brace].text!="{":
            continue
        if name.startswith("UMSW_Store"):
            stores[name]="".join(v.text for v in stream[brace:ends[brace]])
        if name in phases and user_fields:
            for j in range(brace+1,ends[brace]):
                if not stream[j].text.startswith("UMSD47_") or stream[j+1].text!="(":
                    continue
                args=[v.text for v in stream[j+2:ends[j+1]]]
                if len(args)!=7 or args[1::2]!=[","]*3 or args[-1]!=phases[name]:
                    raise ValueError(f"Invalid UserData phase in {name}")
                routes[name][(stream[j].text,args[0],args[2]+"."+args[4])]+=1
        if name=="UMS_AutoSave" and probes:
            for j in range(brace+1,ends[brace]):
                if stream[j].text=="UMSX_PrimeCatalog" and stream[j+1].text=="(":
                    prime.add(tuple(v.text for v in stream[j+2:ends[j+1]]))
        if not any(name in names for names in expected.values()):
            continue
        body="".join(v.text for v in stream[brace:ends[brace]])
        if name in expected["LastUnitContinuation"]:
            reloads=set(re.findall(r"uwLastUnit47=(uwDataunit\d+)\[uwSlot\];",body))
            saved=set(re.findall(r"(uwDataunit\d+)\[uwSlot\]=uwLastUnit47;",body))
            for helper,args in re.findall(r"(UMSW_Store\d+_\d+)\(uwSlot,([\w,.-]+)\);",body):
                for index,arg in enumerate(args.split(",")):
                    if arg=="uwLastUnit47":
                        saved.update(re.findall(r"(uwDataunit\d+)\[i\]=a"+str(index)+";",stores.get(helper,"")))
            if "uwLastUnit47=UnitLastCreated();" not in body or not reloads or saved!=reloads:
                raise ValueError(f"{name} missing live unit register capture or reload")
            seen["LastUnitContinuation"].add(name)
        if name in expected["SkipContinuation"]:
            if "if(uwSkip47Active){TriggerSkippableBegin(" not in body:
                raise ValueError(f"{name} missing skip continuation")
            for suffix in ("Active","Group","Count","Callback","Test","Wait"):
                field="uwSkip47"+suffix
                if field+"=uwData" not in body or "[uwSlot]="+field+";" not in body:
                    raise ValueError(f"{name} missing skip frame {field}")
            seen["SkipContinuation"].add(name)
    if seen!=expected or (probes and probes!=[len(prime)]):
        raise ValueError("Missing or duplicate checkpoint capture route")
    for phase, entries in routes.items():
        if entries!=Counter(user_fields):
            raise ValueError(f"Missing, mismatched or duplicate UserData capture in {phase}")
    return dict(catalogProbes=len(prime),userDataFields=len(user_fields), **{k:len(v) for k,v in seen.items()})


def verify(script, callbacks=(), factories=None, inventory=None, scalars=None, private=(), startup=(), region_manifest=None):
    if isinstance(script, ArchiveScripts):
        stream = script.tokens_for(script.game)
        script = script.game
    else:
        stream = PackedTokens(tokens(script))
    ends = pairs(stream)
    parks = core.Effects.verify_parking(script)
    if inventory is not None:
        inventory['verifiedWaitSites'] = parks
    # Check delivered definitions independently of the pre-pack AST. Forward
    # prototypes and calls have no top-level body and are legal repetitions.
    bodies={}
    depth=0
    for i,token in enumerate(stream):
        if token.text=="{":
            if depth==0 and i>1 and stream[i-1].text==")":
                symbol=stream[ends[i-1]-1]
                if symbol.kind=="name" and symbol.text.lower().startswith("ums"):
                    if symbol.text in bodies:
                        raise ValueError(f"Duplicate function {symbol.text} at lines {bodies[symbol.text]} and {symbol.line}")
                    bodies[symbol.text]=symbol.line
            depth+=1
        elif token.text=="}":
            depth-=1
    from ums_scenario.verification.layout import verify_layout_transaction
    verify_layout_transaction(stream, ends)
    from ums_scenario.verification.empty_controls import verify as verify_empty_controls
    verify_empty_controls(stream, ends, startup)
    from ums_scenario.verification.camera_bounds import verify as verify_camera_bounds
    verify_camera_bounds(stream, ends, startup)
    from ums_scenario.verification.live_owners import verify_live_owners
    from ums_scenario.verification.widget_factory import verify_indexed_families
    from ums_scenario.verification.widget_factory import verify_frame_controls
    from ums_scenario.verification.widget_factory import verify_overlays
    from ums_scenario.verification.widget_factory import verify_motion_panels
    from ums_scenario.verification.wait_windows import verify_wait_windows
    windows = verify_wait_windows(stream, ends, startup)
    if inventory is not None and windows:
        inventory["waitWindows"] = windows
    motion = verify_motion_panels(stream, ends, startup)
    if inventory is not None and motion:
        inventory["motionPanels"] = motion
    overlays = verify_overlays(stream, ends, startup)
    if inventory is not None and overlays:
        inventory["waitOverlays"] = overlays
    transfers = verify_frame_controls(stream, ends, startup)
    if inventory is not None and transfers:
        inventory["waitControls"] = transfers
    indexed = verify_indexed_families(stream, ends, startup)
    if inventory is not None and indexed:
        inventory["indexedFamilies"] = indexed
    from ums_scenario.verification.selections import verify_selections
    selections = verify_selections(stream, ends, startup)
    if inventory is not None and selections:
        inventory["selectionBindings"] = selections
    from ums_scenario.verification.widget_fades import verify_widget_fades
    from ums_scenario.verification.vacant_slots import verify_vacant_slots
    from ums_scenario.verification.widget_claims import verify_guarded_transfers
    guarded = verify_guarded_transfers(stream, startup)
    if inventory is not None and guarded:
        inventory["guardedTransfers"] = guarded
    vacant = verify_vacant_slots(stream, startup)
    if inventory is not None and vacant:
        inventory["vacantSlots"] = vacant
    from ums_scenario.verification.panel_repair import verify_panel_repairs
    repaired = verify_panel_repairs(stream, ends, startup)
    if inventory is not None and repaired:
        inventory["panelRepairs"] = repaired
    fades = verify_widget_fades(stream, ends, startup)
    if inventory is not None and fades:
        inventory["claimedFades"] = fades
    from ums_scenario.verification.click_routes import verify_click_routes
    clicks = verify_click_routes(stream, ends, startup)
    if inventory is not None and clicks:
        inventory['clickRoutes'] = clicks
        inventory['clickSelections'] = sum(row.startswith('ClickSelection48\t') for row in startup)
    live = verify_live_owners(stream, ends, startup, packed_script=True)
    if inventory is not None and live:
        inventory["liveOwners"] = live
    shared = verify_shared_ui(stream, ends, startup)
    if inventory is not None and shared:
        inventory["sharedUI"] = shared
    stock=verify_stock_panels(stream,ends,startup)
    from ums_scenario.verification.panel_surfaces import verify_writers
    panel_surfaces = verify_writers(stream, ends, startup)
    if inventory is not None and panel_surfaces:
        inventory["panelSurfaces"] = panel_surfaces
    if inventory is not None and stock:
        moved=sum(row.startswith("StagedPosition\tControl\t") for row in startup)
        owned=sum(row.startswith("OwnedPosition\tControl\t") for row in startup)
        inventory["ownedPlacements"]=owned
        native=sum(row.startswith("LiveControl48\tControl\t") for row in startup)
        if native:
            inventory["nativePlacements"]=native
        inventory["stockPanels"]=stock-moved-owned-native
        inventory["stagedPlacements"]=moved
    verify_private_workers(stream, ends, private)
    adopted = verify_library_dispatches(stream, ends, startup)
    if inventory is not None and adopted:
        inventory["libraryDispatches"] = adopted
    from ums_scenario.verification.null_handles import verify_null_handles
    verify_null_handles(stream, ends, startup)
    from ums_scenario.verification.region_arguments import verify_arguments
    verify_arguments(stream, ends, startup)
    from ums_scenario.verification.shape_families import verify_families
    verify_families(stream, ends, startup)
    from ums_scenario.verification.scope_areas import verify_scopes
    verify_scopes(stream, ends, startup)
    verify_board_releases(stream,ends,startup)
    verify_startup_bindings(stream,ends,startup)
    if inventory is not None and any(r.startswith("WindowVacancy49\t") for r in startup):
        from ums_scenario.verification.window_records import verify_runtime
        verify_runtime(stream, ends, any(r.startswith("WindowClock49\t") for r in startup))
    verify_range_bindings(stream,ends,startup)
    wrappers = _verified_shape_wrappers(stream,ends) if any(s.startswith("CircleEvents\t") for s in startup) else ()
    replayed=verify_circles(stream,ends,startup,wrappers)
    if inventory is not None and replayed:
        inventory["dynamicCircleEvents"]=replayed
    area_sites=verify_region_bindings(stream,ends,startup)
    if inventory is not None and area_sites:
        inventory["anonymousRegionEvents"]=area_sites
    player_sites=verify_player_bindings(stream,ends,startup)
    if inventory is not None and player_sites:
        inventory["playerEventSelectors"]=player_sites
    if any(row.startswith("RegionReplay49\t") for row in startup):
        from ums_scenario.verification.region_batches import verify_batches
        verify_batches(stream,ends,startup,packed=True)
    bindings=verify_startup_regions(stream,ends,startup,region_manifest)
    if inventory is not None and bindings:
        inventory["startupRegions"]=bindings
    routes=verify_capture_routes(stream,ends,startup)
    if inventory is not None and routes:
        inventory["captureRoutes"]=routes
    from ums_scenario.verification.vision import verify as verify_vision
    if verify_vision(stream,ends,startup) and inventory is not None:
        inventory["visionTransaction"]=1
    staged=verify_staged_ui(stream,ends)
    if inventory is not None and staged:
        inventory["stagedUI"]=staged
    from ums_scenario.verification.mixed_regions import verify as verify_mixed_regions
    verify_mixed_regions(stream,ends,startup,region_manifest)
    from ums_scenario.verification.area_aliases import verify as verify_area_aliases
    verify_area_aliases(stream,startup,region_manifest)
    motion=verify_region_motion(stream,ends,startup,region_manifest)
    if inventory is not None and motion:
        inventory["placedMotion"]=motion
    verify_doodad_actions(stream,ends,startup)
    verify_child_state(stream,ends,startup)
    from ums_scenario.verification.child_presence import verify_child_presence
    verify_child_presence(stream, ends, startup)
    from ums_scenario.verification.image_cells import verify as verify_image_cells
    verify_image_cells(stream, ends, startup)
    from ums_scenario.verification.layout_groups import verify as verify_layout_groups
    peers = verify_layout_groups(stream, ends, startup)
    if inventory is not None and peers:
        inventory["layoutPeers"] = peers
    paired=verify_image_pairs(stream,ends,startup)
    if inventory is not None and paired:
        inventory["imagePairs"]=paired
    labels=verify_inherited_labels(stream,ends,startup)
    if inventory is not None and labels:
        inventory['inheritedLabels']=labels
    presets=verify_presets(stream,ends,startup)
    if inventory is not None and presets:
        inventory["windowPresets"]=presets
    menus=verify_choices(stream,ends,startup)
    if inventory is not None and menus:
        inventory["choiceArrays"]=menus
    verify_startup_ui(stream,ends,startup)
    player_images=verify_player_images(stream,ends,startup)
    if inventory is not None and player_images:
        inventory["playerImages"]=player_images
    copies=verify_control_copies(stream,ends,startup)
    if inventory is not None and copies:
        inventory["controlCopies"]=copies
    from ums_scenario.verification.clock_ages import verify_clock_ages
    verify_clock_ages(stream, ends, startup)
    from ums_scenario.verification.sound_records import verify_sound_records
    verify_sound_records(stream, ends, startup)
    verify_marker_state(stream,ends,startup,packed_script=True)
    if scalars:
        verify_scalar_widgets(stream, ends, scalars, startup)
    if scalars or factories:
        keys=set(scalars or {}) | {k.strip('"') for k in (factories or {})}
        checked=verify_widget_preflight(stream, ends, startup, keys)
        if inventory is not None and checked:
            inventory["widgetPreflight"]=checked
    click_count = verify_click_index(stream, ends, startup)
    if inventory is not None:
        inventory["clickBindings"] = click_count
        inventory["uiJournal"] = journal_sites(stream,ends)
    if callbacks:
        verify_dialogs(stream, ends, callbacks, startup)
    if factories:
        verify_factories(stream,ends,factories)
    workers = set()
    panels, launches = {}, []
    for i, t in enumerate(stream[:-4]):
        if t.text == "bool" and stream[i+1].text == "UMSW_Launch" and stream[i+2].text == "(":
            brace = ends[i+2]+1
            if stream[brace].text == "{":
                launches.append(script[t.start:stream[ends[brace]].end])
        if not (t.text == "bool" and stream[i+1].text.startswith("UMSW_Run")
                and stream[i+2].text == "("):
            continue
        brace = ends[i+2]+1
        if stream[brace].text != "{":
            continue
        name = stream[i+1].text
        if name in workers:
            raise ValueError(f"Duplicate worker {name}")
        try:
            body = script[t.start:stream[ends[brace]].end]
            verify_worker(body)
            if '"UMS47.Sequence."' in body:
                panels[name.removeprefix("UMSW_Run")] = body
        except ValueError as exc:
            raise ValueError(f"{name}, line {t.line}: {exc}") from exc
        workers.add(name)
    verify_panels(panels, launches)
    from ums_scenario.verification.sequence_fades import verify as verify_sequence_fades
    fades = verify_sequence_fades(stream,panels)
    if fades and inventory is not None:
        inventory["sequenceFadeSlots"] = fades
    return workers


def verify_vision_table(sources, declared):
    """Check packed calls, including adapters hosted in local includes."""
    names={"DataTableSetRevealer","UMSR47_DataTableSetRevealer","UMSR47_SaveVision",
           "UMSR47_SaveTableSight","UMSR47_ClearTableSight","UMSR47_LoadVision","UMSR47_LoadTableSight"}
    count=Counter()
    for source in sources:
        if "DataTableSetRevealer" not in source and "UMSR47_" not in source:
            continue
        stream=component_tokens(sources, source)
        for i in range(1,len(stream)-1):
            fn=stream[i].text
            if fn in names and stream[i+1].text=="(" and stream[i-1].text!="void":
                count[fn]+=1
    if not declared:
        if count["DataTableSetRevealer"]:
            raise ValueError("Revealer table writes without a declared checkpoint route")
        return 0
    if count["DataTableSetRevealer"]!=1 or count["UMSR47_DataTableSetRevealer"]<2:
        raise ValueError("Missing wrapped revealer table writes or raw aliases")
    for fn in names-{"DataTableSetRevealer","UMSR47_DataTableSetRevealer"}:
        if count[fn]!=1:
            raise ValueError(f"{fn} expected once, got {count[fn]}")
    return count["UMSR47_DataTableSetRevealer"]-1


def inspect(archive, tsv, previous=None):
    rows=tsv.read_text(encoding="utf-8-sig").splitlines()
    from ums_scenario.verification.field_inventory import field_counts
    field_counts(rows)
    callbacks=dialog_callbacks(rows)
    factories=widget_factories(rows)
    counts = Counter(line.partition("\t")[0] for line in rows)
    with tempfile.TemporaryDirectory() as work:
        root = Path(work) / "components"
        stage_map(archive,root)
        from ums_scenario.compiler.regions import placed_regions
        # Checks for external registrations inspect the assembled game code.
        combined = ("CameraBounds49", "RegisteredPointer49", "RegisteredClick49",
                    "RegisteredSelection50", "RegisteredChecked49", "WindowPreset",
                    "PlayerBinding", "RangePointBinding", "EventRegionBinding", "CircleEvents")
        source = (game_source(root) if any(counts[key] for key in combined)
                  else (root / "MapScript.galaxy").read_text(encoding="utf-8-sig"))
        sources = ArchiveScripts(root, source)
        if factories or counts["BorrowedControl48"]:
            verify_claims(sources, factories, rows)
        scalars = scalar_widgets(rows)
        if scalars:
            verify_source_claims(sources, scalars, rows)
        private = [line.split("\t")[1:] for line in rows if line.startswith("WorkerTrigger\t")]
        private.extend([*line.split("\t")[1:],None] for line in rows if line.startswith("ImmediateTrigger\t"))
        inventory = {"scalarFactories":len(scalars)}
        if counts["UnionListener50"] or counts["LocalListener50"]:
            from ums_scenario.verification.union_listeners import verify as verify_unions
            inventory["observedShapeListeners"] = verify_unions(sources, rows)
        if counts["RegionOrder50"]:
            from ums_scenario.verification.region_batches import verify_observers
            inventory["observedRegionBindings"] = verify_observers(sources, rows)
        migrated = migrated_claims(previous.read_text(encoding="utf-8-sig").splitlines(), rows, scalars) if previous else []
        if migrated or counts["DirectClaim48"] or counts["GuardedClaim48"] or counts["BranchClaim48"]:
            from ums_scenario.verification.widget_claims import verify_observed_claims
            inventory["observedClaims"] = verify_observed_claims(sources, rows + migrated) - len(migrated)
            if migrated:
                inventory["verifiedPriorClaims"] = [line.split("\t")[2] for line in migrated]
        if counts["VisionCursor50"]:
            from ums_scenario.verification.vision import verify_cursor
            inventory["visionCursor"] = verify_cursor(sources, counts["VisionDuration50"])
        if counts["VisionDuration50"]:
            from ums_scenario.verification.vision import duration_routes
            inventory["areaReveals"] = duration_routes(sources, counts["VisionDuration50"])
        if counts["VisionTable"] or any("DataTableSetRevealer" in r for r in rows):
            inventory["visionTableWrites"] = verify_vision_table(sources, counts["VisionTable"])
        workers = verify(sources, callbacks, factories, inventory, scalars, private, rows, placed_regions(root))
    if len(workers) < counts["ResumableWait"] + counts["CustomWait"]:
        raise ValueError("Missing compiled callbacks")
    return dict(**inventory, workers=len(workers), dialogCallbacks=len(callbacks), widgetFactories=len(factories), **{key:counts[key] for key in
        ("GalaxyCall","ResumableWait","CustomWait","PrivateCallback","Blocked","Unsupported","Partial")})


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("archive", type=Path)
    cli.add_argument("report", type=Path)
    cli.add_argument("--previous", type=Path, help="Recheck direct UI claims from the previous report")
    args = cli.parse_args()
    print(json.dumps(inspect(args.archive,args.report,args.previous)))
