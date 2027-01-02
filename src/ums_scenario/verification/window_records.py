"""Verify the window bank key and slot separately for each emitted phase."""
import hashlib
import json
import re
from ..parser.lexer import tokens


def verify_windows(stream, ends, rows, *, packed=False):
    owned = {r.split("\t")[2] for r in rows if r.startswith("WindowVacancy49\tTimerWindow\t")}
    described = {r.split("\t")[2] for r in rows
                 if r.startswith(("Supported\tTimerWindow\t", "Partial\tTimerWindow\t"))
                 and "\tOwned window." in r}
    if owned != described:
        raise ValueError("Inconsistent owned timer window inventory")
    clocks = {r.split("\t")[2]:r.split("\t")[3] for r in rows if r.startswith("WindowClock49\tTimerWindow\t")}
    supported = {r.split("\t")[2] for r in rows if r.startswith("Supported\tTimerWindow\t") and "\tOwned window." in r}
    startup = {r.split("\t")[2] for r in rows if r.startswith("Supported\ttimer\t")
               and r.split("\t",3)[3].startswith(("Startup timer array.", "Single startup timer."))}
    layouts = {r.split("\t")[2]:r.split("\t")[3].split(",") for r in rows
               if r.startswith("WindowLayout49\tTimerWindow\t")}
    records = {}
    for r in rows:
        if not r.startswith("WindowRecord50\tTimerWindow\t"):
            continue
        _, _, path, raw = r.split("\t")
        recipe = json.loads(raw)
        if (path in records or not isinstance(recipe, str) or not recipe.startswith("TimerWindowCreate(")
                or ("." not in path and not re.fullmatch(r"[a-zA-Z_]\w*\[i0\]", path))):
            raise ValueError("Invalid timer window record recipe")
        records[path] = recipe
    if not {path for path in clocks if "." in path} <= records.keys() <= clocks.keys():
        raise ValueError("Missing or unexpected timer window record recipe")
    if layouts.keys() - clocks.keys():
        raise ValueError("Missing layout owner")
    if set(clocks.values()) - startup:
        raise ValueError("Missing timer window startup owner")
    if supported != clocks.keys():
        raise ValueError("Missing or unexpected timer window clock proof")
    if not clocks.keys() <= owned:
        raise ValueError("Unowned timer window clock")
    if not owned:
        return
    by_key = {}
    pending = {}
    for path in owned:
        key = '"A' + hashlib.sha256((path+"TimerWindow").encode()).hexdigest()[:16] + '"'
        indexes = "".join('+"_"+IntToString(i%d)' % i for i in range(path.count("[")))
        by_key[key] = path
        for phase, checks in {
            "Save": [f'UMS_SaveBool(k+"Live",{path}>0);', f'UMS_SaveInt(k+"Vacant49",{path});',
                     f'UMS_WindowState(k,{path},true);'],
            "PrepareFields": [f'{path}=UMSF49_RetireWindow(k,{path});'],
            "CheckFields": ['if(!UMSF49_TimerWindowRecord(k))', 'if(!UMSF49_WindowVacancy(k))'],
            "Restore": [f'UMS_WindowState(k,{path},false);', f'UMSF49_CheckWindowPresence(k,{path});'],
        }.items():
            if path in clocks and phase in ("Save","Restore"):
                checks.append(f'UMSF49_WindowClock(k,{path},{clocks[path]},{str(phase=="Save").lower()});')
            if path in records and phase in ("PrepareFields", "Restore"):
                from ..source import arguments
                head, tail = records[path].split("); "+path+" = TimerWindowLastCreated();", 1)
                args = arguments(head[len("TimerWindowCreate("):])
                if len(args) != 4 or args[0] != clocks[path]:
                    raise ValueError("Wrong timer window record source")
                if phase == "PrepareFields":
                    checks.append(path+"="+head+");")
                else:
                    checks.append("TimerWindowSetTitle("+path+","+args[1]+");")
                checks.extend(part+";" for part in tail.split(";") if part.strip())
            if path in layouts and phase in ("PrepareFields", "Restore"):
                style, flag, anchor, x, y = layouts[path]
                checks.extend([f"TimerWindowSetStyle({path},{style},{flag});",
                               f"TimerWindowSetAnchor({path},{anchor},{x},{y});"])
            if phase=="CheckFields" and path in records:
                checks.append("if(!UMSF50_WindowTitle(k))")
            pending["UMS_Auto"+phase, key] = [f'k={key}{indexes};', *checks]

    functions = {name for name, _ in pending}
    for i, t in enumerate(stream[:-3]):
        if t.text not in functions or stream[i+1].text != "(":
            continue
        start = ends[i+1]+1
        if start >= len(stream) or stream[start].text != "{":
            continue
        stop = ends[start]
        offsets = [j for j in range(start+1,stop-2)
                   if stream[j].text=="k" and stream[j+1].text=="="]
        for j, end in zip(offsets, offsets[1:]+[stop]):
            key = stream[j+2].text
            if key not in by_key:
                continue
            checks = pending.pop((t.text,key),None)
            if not checks:
                raise ValueError(f"Duplicate timer window binding {t.text} {by_key[key]}")
            body = tuple(token.text for token in stream[j:end])
            if t.text == "UMS_AutoCheckFields" and body.count("UMSF50_WindowTitle") != int(by_key[key] in records):
                raise ValueError(f"Unmatched timer window title check {by_key[key]}")
            for check in checks:
                tracked = {"TimerWindowCreate", "TimerWindowSetTitle", "TimerWindowShowBorder"}
                expected = tuple("UMSX_"+token.text if packed and token.text in tracked else token.text
                                 for token in tokens(check))
                if sum(body[k:k+len(expected)] == expected for k in range(len(body))
                       if body[k] == expected[0]) != 1:
                    raise ValueError(f"Invalid timer window binding {t.text} {by_key[key]} {check}")
    if pending:
        raise ValueError(f"Missing timer window phase {next(iter(pending))}")


def verify_runtime(stream, ends, require_clock):
    """The shipped library may lag behind the source templates. Check producers too."""
    obligations = {"UMS_WindowState": ['"Window visibility mismatch "', 'TimerWindowVisible(window,q)']}
    gui = "libA55E0401_gf_GuiWindowState"
    if any(t.text==gui for t in stream):
        obligations["UMS_WindowState"] = [gui+"(key,window,save);"]
        obligations[gui] = ['"Window visibility mismatch "', 'TimerWindowVisible(lp_window,lv_q)']
    if require_clock:
        obligations["UMSX_TimerWindowCreate"] = [
            'DataTableSetTimer(true,"UMS49.Clock."+IntToString(window),clock);',
            'DataTableSetInt(true,"UMS47.Border."+IntToString(window),0);',
            'DataTableSetText(true,"UMS47.Window."+IntToString(window),title);',
        ]
    for i, t in enumerate(stream[:-3]):
        if t.text not in obligations or stream[i+1].text!="(":
            continue
        start = ends[i+1]+1
        if start>=len(stream) or stream[start].text!="{":
            continue
        body = tuple(token.text for token in stream[start:ends[start]])
        for expr in obligations.pop(t.text):
            expected = tuple(token.text for token in tokens(expr))
            if not any(body[k:k+len(expected)]==expected for k in range(len(body))):
                raise ValueError(f"Stale embedded library in {t.text}: missing {expr}")
        if not obligations:
            return
    raise ValueError(f"Missing embedded window runtime {sorted(obligations)}")
