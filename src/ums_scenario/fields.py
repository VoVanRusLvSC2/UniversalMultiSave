"""Generate typed checkpoint readers, writers and UI bindings."""

import hashlib
import re

from .analysis.ownership import ownership
from .analysis.globals import ScriptState
from .analysis.ui_factory import image_builders
from .films import CINEMA
from .presentation import binding_key
from .source import (
    LIVE,
    PARTIAL,
    PATH,
    TYPES,
    UI,
    arguments,
    clean,
    discover,
    fields,
    read,
    shape,
    symbol,
)
from .templates import Lifecycle, galaxy

# Only maps already using campaign AI need the campaign natives.
AI_STATE = galaxy("AIOptions")

# Wave membership is stored through UMS unit references. Never save a wave handle.
AI_WAVES = galaxy("AIWaves")


def layout_recipes(source):
    """Recognize immutable XML paths only. Never create a missing stock panel."""
    candidates = {}
    pattern = (
        r"\bDialogControlHookupStandard\(\s*(c_triggerControlType\w+)\s*,\s*"
        r'("[a-zA-Z0-9_/$.:@ -]+")\s*\);\s*(gv_\w+(?:\.\w+)*)\s*=\s*DialogControlLastCreated\(\);'
    )
    mask = clean(source)
    for m in re.finditer(pattern, source):
        if not mask.startswith("DialogControlHookupStandard", m.start()):
            continue
        candidates.setdefault(m[3], set()).add((m[1], m[2]))
    return {
        path: next(iter(keys)) for path, keys in candidates.items() if len(keys) == 1
    }


def library_credential(path, kind):
    """Library credentials belong to the live installation, never a portable checkpoint."""
    if kind != "string" or not re.match(r"^lib\w+_gv_", path, re.I):
        return False
    name = re.sub(r"\[[^\]]*\]|_", "", path.rsplit(".", 1)[-1]).casefold()
    return name.endswith(("password", "passphrase", "privatekey", "clientsecret",
                          "accesstoken", "authtoken", "apikey"))


def named_variables(source, root):
    """Distinguish a real multiword GUI label from a random 16-letter symbol."""
    ids = {node.get("Id") for node in root.findall("Element[@Type='Variable']")}
    labels = {}
    for path in source.glob("*.SC2Data/LocalizedData/TriggerStrings.txt"):
        for line in read(path).splitlines():
            match = re.fullmatch(
                r"Variable/Name/([0-9A-Fa-f]{8})=([A-Za-z]+(?: +[A-Za-z]+)+)", line
            )
            if match and match[1] in ids:
                key = match[2].replace(" ", "").lower()
                if len(key) == 16:
                    labels.setdefault(key, set()).add(match[1])
    return {name for name, ids in labels.items() if len(ids) == 1}


def generate(
    source,
    dialogs,
    controls,
    reference=None,
    cinema=False,
    expanded=False,
    named=(),
    lifecycle=None,
    pins=None,
    owners=None,
    scripts=None,
    transformed=None,
    image_recipes=None,
    revision=None,
):
    """Emit only bindings recognized in this map and list every skipped field."""
    code = clean(source)
    pins = pins or {}
    image_recipes = image_recipes or {}
    owners = owners or {}
    if re.search(r"\bUMS_(?:BindScenario|AutoBind)\s*\(", code):
        raise ValueError("Start from the clean map, without prior bindings.")
    frames = layout_recipes(source) if expanded else {}
    stock = set()
    if frames and "DialogControlDestroyAll" not in code:
        from .frontend.recovery_ast import index
        tree = index(source)
        if not tree["errors"]:
            stock = set(tree["stockHooks"]) & frames.keys()
    windows = window_templates(source) if expanded else {}
    builders = dialog_templates(source) if expanded else {}
    if expanded:
        for path, recipe in image_builders(source).items():
            if path in builders:
                # The last creator cannot be inferred from two unrelated factories.
                del builders[path]
            else:
                builders[path] = recipe
    scripts = scripts or ScriptState()
    hints = discover(code)
    boards = {
        shape(field) for field in re.findall(
            r"\b(" + PATH + r")\s*=\s*(?:BoardLastCreated|BoardCreate)\s*\(", code
        )
    } if expanded else set()
    track_boards = expanded and bool(boards or re.search(r"\bBoardCreate\s*\(", code))
    hints.update(scripts.hints)
    # A positive id may still name a destroyed object. Never probe such ids.
    destroyed = {
        shape(path)
        for path in re.findall(
            r"\b(?:TimerWindow|Ping|Objective)Destroy\s*\(\s*(" + PATH + r")\s*\)", code
        )
    }
    # Only own objective variables with a direct factory assignment and a clearable lifetime.
    goals = {
        shape(v)
        for v in re.findall(
            r"(?m)^\s*(" + PATH + r")\s*=\s*ObjectiveLastCreated\(\);", code
        )
    }
    destroyed_all = set(
        re.findall(r"\b(TimerWindow|Ping|Objective)DestroyAll\s*\(", code)
    )
    other = None
    if reference is not None:
        other = {p: (t, a) for p, t, a in fields(clean(reference))}
    manual = {symbol(x): "Dialog" for x in dialogs}
    manual.update({symbol(x): "Control" for x in controls})
    report = ["Mode\tType\tField\tReason"]
    rows = []
    absent = set()
    report.extend(scripts.warnings)
    # A hand-written record may also match the GUI naming pattern. Give the
    # parsed declaration exclusive ownership and never serialize a field twice.
    gui_rows = [
        row for row in fields(code)
        if re.match(r"\w+", row[0])[0] not in scripts.roots
    ]
    roots = {p.split("[", 1)[0] for p, _, _ in gui_rows if "[]." in shape(p)}
    managed_fields = ownership(transformed, roots) if transformed and roots else {}
    grids=set()
    isolated={}
    script_paths = {name for name,_,_ in scripts.rows}
    for path, t, loops in gui_rows + scripts.rows:
        if path.lower().startswith("gt_ums"):
            continue
        if library_credential(path, t):
            report.append(f"Unsupported\t{t}\t{path}\tLibrary credential retained by the live library, excluded from portable banks")
            continue
        # Independent exports take precedence over a display-name match.
        anonymous = any(
            kind == "gt" or name not in named
            for kind, name in re.findall(r"\b(gv|lv|gt)_([a-z]{16})\b", path)
        )
        if path in script_paths:
            report.append(f"ScriptGlobal\t{t}\t{path}\tMap-owned Galaxy declaration")
        elif path in pins:
            identity = "PinnedTrigger" if t == "trigger" else "PinnedMember"
            report.append(f"{identity}\t{t}\t{path}\tGUI ID {pins[path]}")
        elif (other is not None and other.get(path) != (t, loops)) or (
            other is None and anonymous
        ):
            report.append(
                f"Unstable\t{t}\t{path}\tDeclaration changed or name is unstable"
            )
            continue
        if t == "int":
            t = hints.get(shape(path), t)
            for name in list(manual):
                if shape(name) == shape(path):
                    t = manual.pop(name)
        evidence = managed_fields.get(shape(path))
        if evidence and evidence[0] == t:
            report.append(f"{evidence[1]}\t{t}\t{path}\t{evidence[2]}")
            continue
        if expanded and shape(path) in owners and t in ("Ping", "actor", "revealer"):
            report.append(f"Partial\t{t}\t{path}\t{owners[shape(path)]}")
            continue
        managed = (
            expanded
            and t == "Objective"
            and shape(path) in goals
            and t not in destroyed_all
        )
        if (
            not managed
            and t in {"Ping", "TimerWindow", "Objective"}
            and (shape(path) in destroyed or t in destroyed_all)
            and not (
                t == "TimerWindow"
                and windows.get(shape(path))
                and t not in destroyed_all
            )
        ):
            report.append(
                f"Unsupported\t{t}\t{path}\tUnsafeLifetime: the map destroys this handle"
            )
            continue
        if path in script_paths and t == "trigger" and re.search(
            r"\bTriggerDestroy\s*\(\s*" + re.escape(re.match(r"\w+",path)[0]) + r"\b",code
        ):
            report.append(f"Unsupported\t{t}\t{path}\tDestroyed script trigger")
            continue
        if path in script_paths and t=="Control" and path in image_recipes:
            report.append(f"ImageRebind\tControl\t{path}\tRecreate literal image on surviving dialog")
            rows.append((path,t,loops))
            continue
        parent = scripts.guarded_widgets.get(shape(path))
        if expanded and parent and ((t=="Dialog" and parent==path) or (t=="Control" and parent!=path)):
            isolated[path]=parent
            report.append(f"Partial\t{t}\t{path}\tLive UI only. Skip retired parent {parent}")
            rows.append((path,t,loops))
            continue
        if (expanded and t in UI and scripts.widgets.get(shape(path)) == t
                and path not in stock and path not in image_recipes
                and not (t == "Control" and loops and re.match(r"lib\w+_gv_", path))):
            report.append(f"Partial\t{t}\t{path}\tAST isolated UI lifetime, live properties only")
            rows.append((path,t,loops))
            continue
        if path in script_paths and t in UI and path not in stock and re.search(
            r"\bDialog(?:Control)?Destroy(?:All)?\s*\((?!\s*(?:libA55E0401_gv_ums_\w+|uwFilmDialog)\s*\))",code
        ):
            report.append(f"Unsupported\t{t}\t{path}\tUntracked script UI lifetime")
            continue
        if t in UI and path not in stock and re.search(
            r"\bDialog(?:Control)?Destroy(?:All)?\s*\(\s*(?:gv_|EventDialogControl|DialogLastCreated|\))",
            code,
        ):
            report.append(
                f"Unsupported\t{t}\t{path}\tUnsafeLifetime: the map destroys UI handles"
            )
            continue
        if expanded and path in script_paths and re.match(r"lib\w+_gv_",path) and t=="Control" and loops:
            # Keep large menu grids out of the mod's fixed-size widget registry.
            grids.add(path)
            report.append(f"Partial\tControl\t{path}\tSparse placement, size and visibility on live library controls")
            rows.append((path,t,loops))
            continue
        if managed:
            mode, reason = (
                "Supported",
                "Managed objective with text, state, visibility and lifetime",
            )
        elif t == "revealer":
            # Never infer absence from the declaration alone. Check the live handle
            # during both capture passes and reject surprises from external code.
            leaf = path.rsplit(".", 1)[-1].split("[")[0]
            if expanded and len(re.findall(r"\b" + re.escape(leaf) + r"\b", code)) == 1:
                absent.add(path)
                mode, reason = (
                    "Partial",
                    "Absent only. A non-null handle blocks capture.",
                )
            else:
                mode, reason = "Unsupported", PARTIAL[t]
        elif t in PARTIAL:
            mode, reason = "Partial", PARTIAL[t]
        elif t in TYPES or t == "playergroup":
            mode, reason = "Supported", "Typed checkpoint value"
        elif t == "Cutscene" and cinema:
            mode, reason = (
                "Partial",
                "Tracked scene slot, estimated cursor or named bookmark",
            )
        else:
            mode, reason = "Unsupported", "No safe value decoder or live handle binding"
        if t == "int" and shape(path) in boards:
            mode, reason = "Partial", "Board slots and observed text, header, icon, font, color, anchor and visibility"
        if expanded and t == "timer":
            reason = (
                "Observed start, clock and period. Unobserved timers retain pause only."
            )
        if t == "TimerWindow" and windows.get(shape(path)):
            reason = "Generated builder and per-player visibility"
        if t == "Dialog" and path in builders:
            reason = "UI-only builder and live controls"
        report.append(f"{mode}\t{t}\t{path}\t{reason}")
        rows.append((path, t, loops))
    if manual:
        raise ValueError("Unknown integer handle: " + next(iter(manual)))

    def slots(loops):
        count = 1
        for _, size in loops:
            count *= int(size)
        return count

    if expanded and sum(slots(a) for _, t, a in rows if t == "trigger") > 1024:
        # A dispatch table of named triggers does not own additional handlers.
        # Keep each named registration. Reject expressions and computed targets.
        named_handlers = {p for p,t,a in rows if t=="trigger" and not a and p.startswith("gt_")}
        for path, kind, dims in rows.copy():
            if kind!="trigger" or slots(dims)<=512 or "." in path:
                continue
            base = path.split("[")[0]
            from .parser.lexer import tokens, pairs
            ts = list(tokens(source))
            links = pairs(ts)
            words = [token.text for token in ts]
            writes = 0
            for i, word in enumerate(words):
                if word != base:
                    continue
                j = i+1
                while words[j] == "[":
                    j = links[j]+1
                if j == i+1:
                    if words[i-1] == "]" and words[j] == ";":
                        continue
                    break
                if words[j] == "=":
                    if words[j+1] not in named_handlers or words[j+2] != ";":
                        break
                    writes += 1
            else:
                if writes:
                    rows.remove((path,kind,dims))
                    report[:] = [row for row in report if not row.startswith(f"Partial\ttrigger\t{path}\t")]
                    report.append(f"Partial\ttrigger\t{path}\tNamed handlers registered independently. Dispatch table membership stays live.")
    if sum(slots(a) for _, t, a in rows if t == "trigger") > 1024:
        raise ValueError("More than 1024 trigger registrations.")
    signature = (
        (rows, sorted(pins.items()), sorted(owners.items()), sorted(absent))
        if expanded
        else rows
    )
    # A selected button is a reference into a control collection. Replaying
    # properties against the later selection would modify the wrong button.
    controls = {path.split("[")[0]: (path, dims) for path, kind, dims in rows
                if kind == "Control" and "." not in path}
    aliases = {}
    if expanded and controls:
        sources = {}
        for dest, src in re.findall(
            r"(?m)^\s*(\w+)(?:\[[^\n;]+\])?\s*=\s*(\w+)(?:\[[^\n;]+\])?\s*;", clean(code)
        ):
            if dest in controls and src not in ('c_invalidDialogControlId','0'):
                sources.setdefault(dest,set()).add(src)
        for dest, targets in sources.items():
            if len(targets)!=1:
                continue
            src=next(iter(targets))
            if src in controls and src!=dest and controls[src][1]:
                path=controls[dest][0]
                aliases[path]=controls[src]
                report.append(f"ControlAlias\tControl\t{path}\tIndex into {src}")
    # Event IDs can outlive a local window. A click result is a scalar
    # comparison token, not proof that its originating button is still live.
    click_ids = set()
    if expanded and controls:
        assignments = {}
        for match in re.finditer(r"\b(\w+)\s*=(?!=)\s*([^;]+);", clean(code)):
            if match[1] in controls:
                assignments.setdefault(match[1],set()).add(re.sub(r"\s+","",match[2]))
        for dest, values in assignments.items():
            if not controls[dest][1] and values - {"0","c_invalidDialogControlId"} == {"EventDialogControl()"}:
                click_ids.add(dest)
                report.append(f"EventToken\tControl\t{dest}\tSame-session click ID only")
    if click_ids:
        signature=(signature,"event-token",sorted(click_ids))
    if aliases:
        signature=(signature,"control-alias",sorted(aliases.items()))
    sparse_defaults = {"text": "null", "int": "0", "bool": "false", "unit": "null",
                       "unitgroup": "UnitGroupEmpty()", "point": "null"}
    sparse = {path for path, kind, dims in rows if expanded and kind in sparse_defaults
              and slots(dims) >= 512 and path not in absent}
    if sparse:
        signature = (signature, "occupancy30", sorted(sparse))
    if isolated:
        signature = (signature,"live-ui",sorted(isolated.items()))
    schema = hashlib.sha256(repr(signature).encode()).hexdigest()[:16]
    lines = [galaxy("LibraryLayout")] if grids else []
    if isolated:
        lines.append(galaxy("IsolatedUI"))
    ai = bool(
        re.search(
            r"\b(?:AICampaignStart|AISetDifficulty|AISetAPM|AIAttackWaveSend|AIWaveSend)\s*\(",
            code,
        )
    )
    if ai:
        lines.append(AI_STATE + AI_WAVES)
        report.append("CampaignAI\t36\tPublic options on active campaign computers")
    if cinema:
        lines.append(CINEMA)
    if expanded:
        eligible = {path for path,kind,_ in rows if kind=="Dialog"}
        for path, body in builders.items():
            if path not in eligible:
                continue
            param = "int i0" if "[i0]" in path else ""
            lines.append(
                "// Rebuild the window without replaying scenario actions.\nvoid UMSX_UI"
                + binding_key(path, "Dialog")
                + f"({param}) {{"
                + body
                + "\n}"
            )
    # Reserve distinct names if the map itself owns a variable called k,
    # mask, p or i0. Mark the root of each conflicting expression until the
    # local identifiers have been renamed, including array subscripts.
    conflicts = {n for n in scripts.roots if re.fullmatch(r"k|mask|p|i\d+", n)}
    labels = {}
    for name in sorted(conflicts):
        fresh = "umsLocal_" + name
        while re.search(r"\b"+fresh+r"\b",code):
            fresh += "_"
        labels[name]=fresh
    for action in (
        ["Refresh", "Save", "Restore", "Prepare"]
        if expanded
        else ["Refresh", "Save", "Restore"]
    ):
        first_line = len(lines)
        save = action == "Save"
        lines += [
            "// "
            + {
                "Refresh": "Refresh handles created by late map events.",
                "Save": "Write supported map globals.",
                "Restore": "Apply values after world objects exist.",
                "Prepare": "Bind new live handles before applying the snapshot.",
            }[action],
            "void UMS_Auto" + action + "() {",
            "    string k;",
            "    int p;",
            "    int mask;",
            *(["    int scanCost=0;"] if sparse and action in ("Save", "Restore") else []),
            *([f"    int slot{i};" for i in range(max(len(d) for _,d in aliases.values()))] if aliases else []),
        ]
        lines += [
            f"    int i{i};"
            for i in range(max((len(a) for _, _, a in rows), default=0))
        ]
        if action=="Restore" and any(t=="soundlink" for _,t,_ in rows):
            lines.append("    soundlink umsEmptySound;")
        if action == "Save":
            if revision:
                if not re.fullmatch(r"[a-f0-9]{24}",revision):
                    raise ValueError("Invalid game revision")
                lines.append(f'    UMS_SaveString("MapRevision42","{revision}");')
            lines.append(f'    UMS_SaveString("Bindings19","{schema}");')
        if action == "Restore":
            lines.append(
                f'    if (UMS_LoadString("Bindings19")!="{schema}") {{ DataTableSetString(true,"UMS.FieldReport","Bindings missing or changed. Map variables untouched."); return; }}'
            )
        if track_boards and action in ("Save", "Restore"):
            lines.append("    UMSX_BoardIO(" + str(save).lower() + ");")
        if cinema and action in ("Save", "Restore"):
            lines.append("    UMS_Film" + action + "();")
        if ai and action in ("Save", "Restore"):
            lines.append("    UMSA_Waves(" + str(save).lower() + ");")
            lines.append("    UMSA_Options(" + str(save).lower() + ");")
        ordered = (
            sorted(rows, key=lambda field: {"timer": 0, "TimerWindow": 2, "Control": 3}.get(field[1], 1))
            if action == "Prepare"
            else rows
        )
        if aliases:
            ordered=sorted(ordered,key=lambda row: row[0] in aliases)
        for path, t, loops in ordered:
            if path in image_recipes and action not in ("Save","Prepare"):
                continue
            if (path in grids or path in isolated) and action not in ("Save","Prepare"):
                continue
            if action == "Prepare" and t not in (
                "timer",
                "TimerWindow",
                "Dialog",
                "Control",
            ):
                continue
            if action == "Refresh":
                if t not in UI | {"trigger"}:
                    continue
            elif expanded and (
                t == "Dialog"
                and action in ("Save", "Prepare")
                or t == "Control"
                and action in ("Save", "Prepare")
            ):
                pass
            elif (
                t not in TYPES
                and path not in absent
                and t not in LIVE
                and t not in {"Objective", "playergroup", "timer", "text"}
                and not (cinema and t == "Cutscene")
            ):
                continue
            key = "A" + hashlib.sha256((path + t).encode()).hexdigest()[:16]
            pad = "    "
            compact = path in sparse and action in ("Save", "Restore")
            if compact:
                lines += ["    p=0;", "    mask=0;"]
            for i, size in loops:
                lines += [pad + i + "=0;", pad + f"while ({i}<{size}) {{"]
                pad += "    "
            root_name = re.match(r"\w+",path)[0]
            v = ("@global@" if root_name in conflicts else "") + path
            lines.append(
                pad
                + 'k="'
                + key
                + '"'
                + "".join('+"_"+IntToString(' + i + ")" for i, _ in loops)
                + ";"
            )
            if path in click_ids:
                if action == "Save":
                    stmt = f"UMS_SaveInt(k,{v});"
                elif action == "Prepare":
                    stmt = f"if (libA55E0401_gv_ums_sameSession) {{ {v}=UMS_LoadInt(k); }} else {{ {v}=c_invalidDialogControlId; }}"
                else:
                    stmt = ""
            elif path in aliases:
                target,dims=aliases[path]
                for j,(index,_) in enumerate(dims):
                    target=target.replace("["+index+"]",f"[slot{j}]")
                if action=="Save":
                    stmt="p=0; mask=0; "
                    for j,(_,size) in enumerate(dims):
                        stmt+=f"slot{j}=0; while (slot{j}<{size}) {{ "
                    stmt+=f"p+=1; if ({v}>0 && {target}=={v}) {{ mask=p; }} "
                    for j in reversed(range(len(dims))):
                        stmt+=f"slot{j}+=1; }} "
                    stmt+='UMS_SaveInt(k+"Alias",mask);'
                elif action=="Prepare":
                    stmt=f'p=UMS_LoadInt(k+"Alias"); {v}=c_invalidDialogControlId; if (p>0 && p<={slots(dims)}) {{ p-=1; '
                    for j,(_,size) in reversed(list(enumerate(dims))):
                        stmt+=f"slot{j}=p%{size}; p=p/{size}; "
                    stmt+=f"{v}={target}; }}"
                else:
                    stmt=""
            elif path in isolated:
                stmt=f"UMSL_Widget(k,{v},{isolated[path]},{str(t=='Control').lower()},{str(save).lower()});"
            elif path in grids:
                stmt=f"if ({v}>0) {{ UMSL_Grid(k,{v},{str(save).lower()}); }}"
            elif expanded and action == "Prepare":
                if t == "Control":
                    stmt = f"if ({v}>0) {{ UMSX_Control(k,{v},false); }}"
                    if path in image_recipes:
                        parent, create = image_recipes[path]
                        stmt = (
                            f'if (UMS_LoadBool(k+"Live")) {{ if ({v}<=0 && {parent}>0) {{ {v}={create}; }} {stmt} }} '
                            f'else if ({v}>0) {{ DialogControlDestroy({v}); {v}=c_invalidDialogControlId; }}'
                        )
                    if path in frames:
                        kind, layout = frames[path]
                        stmt = (
                            f'if ({v}<=0 && UMS_LoadBool(k+"Live")) {{ {v}=UMSX_DialogControlHookupStandard({kind},{layout}); }} '
                            + stmt
                        )
                        report.append(f"LayoutBinding\t{kind}\t{path}\t{layout}")
                elif t == "timer":
                    stmt = f"UMSX_Timer(k,{v},false);"
                elif t == "Dialog" and path in builders:
                    index = "i0" if "[i0]" in path else ""
                    stmt = f'if (UMS_LoadBool(k+"Live") && {v}<=0) {{ UMSX_UI{key}({index}); }}'
                elif t == "TimerWindow" and windows.get(shape(path)):
                    stmt = f'if (UMS_LoadBool(k+"Live") && {v}<=0) {{ {windows[shape(path)]} }}'
                else:
                    stmt = ""
                if t in ("Dialog", "TimerWindow"):
                    hide = "DialogSetVisible" if t == "Dialog" else "TimerWindowShow"
                    stmt += f' if (!UMS_LoadBool(k+"Live") && {v}>0) {{ {hide}({v},PlayerGroupAll(),false); }}'
            elif expanded and t == "Control" and action in ("Save", "Restore"):
                # List contents must exist before the ordinary selection pass.
                # Prepare has already replayed the writes. Do not clear the selection again.
                stmt = f"if ({v}>0) {{ UMSX_Control(k,{v},true); }}" if save else ""
                if save and (path in frames or path in image_recipes):
                    stmt = f'UMS_SaveBool(k+"Live",{v}>0); ' + stmt
            elif expanded and save and t == "Dialog":
                stmt = f'UMS_SaveBool(k+"Live",{v}>0);'
            elif t in UI:
                stmt = f"if ({v}>0) {{ UMS_Register{t}(k,{v}); }}"
            elif t == "trigger":
                stmt = f"if ({v}!=null) {{ UMS_RegisterTrigger(k,{v}); }}"
            elif t == "Cutscene":
                stmt = (
                    f"UMS_SaveInt(k,UMS_FilmSlot({v}));"
                    if save
                    else f"if (UMS_LoadInt(k)!=0) {{ {v}=UMS_FilmHandle(UMS_LoadInt(k)); }}"
                )
            elif expanded and t == "TimerWindow":
                if save:
                    stmt = f'UMS_SaveBool(k+"Live",{v}>0); if ({v}>0) {{ UMS_WindowState(k,{v},true); }}'
                else:
                    # TimerWindowLastCreated is process-local. Always target the restored
                    # field, including when reusing an existing window after a rewind.
                    recipe = windows.get(shape(path))
                    skin = ""
                    layers = []
                    if recipe:
                        match = re.fullmatch(
                            r"TimerWindowCreate\((.*?)\); .*? = TimerWindowLastCreated\(\);(.*)",
                            recipe,
                        )
                        if match:
                            owner = arguments(match[1])[0]
                            style = match[2].replace("TimerWindowLastCreated()", v)
                            # Rebinding the timer and switching style rebuild the background.
                            # Reapply authored image types and colors after layout and visibility.
                            layers = re.findall(r"TimerWindowSet(?:Color|ImageType|ProgressColor)\([^;]+;", style)
                            layout = re.sub(r"TimerWindowSet(?:Color|ImageType|ProgressColor)\([^;]+;", "", style)
                            skin = f"TimerWindowSetTimer({v},{owner}); TimerWindowSetTitle({v},{arguments(match[1])[1]});" + layout
                            if "c_timerWindowColorBackground" in style and "c_timerWindowImageBackground" not in style:
                                layers.insert(0, f"TimerWindowSetImageType({v},c_timerWindowImageBackground,c_triggerImageTypeNineSlice);")
                    stmt = f'if ({v}>0 && UMS_LoadBool(k+"Live")) {{ {skin} UMS_WindowState(k,{v},false); {" ".join(layers)} }}'
            elif path in absent:
                stmt = f'if ({v}!=null) {{ DataTableSetString(true,"UMS.Block","Unknown vision handle {path}"); return; }}'
            elif t in LIVE:
                stmt = f"UMS_{LIVE[t]}(k,{v},{str(save).lower()});"
            elif t == "timer":
                stmt = (
                    f"if ({v}!=null) {{ UMS_SaveBool(k,TimerIsPaused({v})); UMS_SaveInt(k,1); }}"
                    if save
                    else f"if ({v}!=null && UMS_LoadInt(k)==1) {{ TimerPause({v},UMS_LoadBool(k)); }}"
                )
                # An idle timer can be running in the newer timeline. Never resume that interval.
                if expanded and save:
                    stmt = f"UMSX_Timer(k,{v},true); if ({v}!=null) {{ UMS_SaveBool(k,UMSX_TimerPaused({v}) || TimerGetDuration({v})<=0.0); UMS_SaveInt(k,1); }}"
                if expanded and not save:
                    stmt = f'if ({v}!=null && UMS_LoadInt(k)==1 && !UMS_LoadBool(k+"Known")) {{ UMSX_SetTimerPause({v},UMS_LoadBool(k)); }}'
            elif t in ("point", "unitgroup"):
                stmt = (
                    f"UMS_SaveBool(k,{v}!=null); if ({v}!=null) {{ UMS_Save{TYPES[t]}(k,{v}); }}"
                    if save
                    else f"if (UMS_LoadBool(k)) {{ {v}=UMS_Load{TYPES[t]}(k); }} else {{ {v}=null; }}"
                )
            elif t == "datetime":
                from .templates import datetime_io
                stmt = datetime_io(v)[0 if save else 1]
            elif t in TYPES:
                fn = TYPES[t]
                stmt = f"UMS_Save{fn}(k,{v});" if save else f"{v}=UMS_Load{fn}(k);"
                if t=="soundlink" and not save:
                    stmt = f'if (UMS_LoadString(k)!="") {{ {stmt} }} else {{ {v}=umsEmptySound; }}'
                if t == "int" and shape(path) in boards:
                    if save:
                        stmt += f' UMS_SaveInt(k+"Board",UMSX_BoardSlot({v}));'
                    else:
                        stmt = f'if (UMS_LoadInt("BoardSlots")>0) {{ {v}=UMSX_BoardHandle(UMS_LoadInt(k+"Board")); }}'
            elif (
                expanded
                and t == "Objective"
                and shape(path) in goals
                and t not in destroyed_all
            ):
                stmt = f"{v}=UMSX_Objective({v},k,{str(save).lower()});"
            elif t == "Objective":
                stmt = (
                    f"if ({v}>0) {{ UMS_SaveInt(k,ObjectiveGetState({v})+1); }}"
                    if save
                    else f"if ({v}>0 && UMS_LoadInt(k)>0) {{ ObjectiveSetState({v},UMS_LoadInt(k)-1); }}"
                )
            elif t == "playergroup":
                stmt = (
                    f"mask=0; if ({v}==null) {{ mask=-1; }} else {{ p=0; while (p<=15) {{ if (PlayerGroupHasPlayer({v},p)) {{ mask=mask | (1<<p); }} p+=1; }} }} UMS_SaveInt(k,mask);"
                    if save
                    else f"mask=UMS_LoadInt(k); if (mask==-1) {{ {v}=null; }} else {{ {v}=PlayerGroupEmpty(); p=0; while (p<=15) {{ if ((mask & (1<<p))!=0) {{ PlayerGroupAdd({v},UMS_GetMappedPlayer(p)); }} p+=1; }} }}"
                )
            if compact:
                # The ordinal spans all dimensions. An unset bit must also undo
                # a value assigned later in the timeline, including localized text.
                key_line = lines.pop()
                mask_key = f'"M{key}"+IntToString(p/30)'
                default = sparse_defaults[t]
                # Empty groups are the usual GUI array initializer. Null is
                # distinct and must survive the round trip as an explicit bit.
                present = (f"{v}==null || UnitGroupCount({v},c_unitCountAll)>0"
                           if t == "unitgroup" else f"{v}!={default}")
                bit = "(1<<(p%30))"
                if save:
                    lines += [pad + f"if ({present}) {{", "    " + key_line,
                              pad + f"    scanCost+=31; mask=mask|{bit}; " + stmt, pad + "}",
                              pad + f"if (p%30==29 || p=={slots(loops)-1}) {{ if (mask!=0) {{ UMS_SaveInt({mask_key},mask); }} mask=0; }}"]
                else:
                    lines += [pad + f"if (p%30==0) {{ mask=UMS_LoadInt({mask_key}); }}",
                              pad + f"if ((mask&{bit})!=0) {{", "    " + key_line,
                              pad + "    scanCost+=31; " + stmt, pad + f"}} else {{ {v}={default}; }}"]
                # Share a yield budget across arrays, including their short tails.
                # Charge more for actual bank I/O than for an empty slot.
                lines += [pad + "p+=1; scanCost+=1;",
                          pad + "if (scanCost>=16384) { Wait(0.0625,c_timeReal); scanCost=0; }"]
            else:
                lines.append(pad + stmt)
            for i, _ in reversed(loops):
                lines.append(pad + i + "+=1;")
                pad = pad[:-4]
                lines.append(pad + "}")
        lines.append("}")
        if labels:
            for j in range(first_line,len(lines)):
                lines[j]=re.sub(r"(?<![.@])\b\w+\b",lambda m:labels.get(m[0],m[0]),lines[j]).replace("@global@","")
    counts = [
        sum(row.startswith(mode + "\t") for row in report)
        for mode in ("Supported", "Partial", "Unsupported", "Unstable")
    ]
    summary = "Fields   {} supported   {} partial   {} skipped   {} unstable".format(
        *counts
    )
    if expanded:
        lines.append(galaxy("PrepareUI"))
        lines = [
            x.replace("void UMS_AutoPrepare()", "void UMS_AutoPrepareFields()")
            for x in lines
        ]
    callbacks = lifecycle if lifecycle is not None else Lifecycle()
    if expanded:
        lines.extend(
            [
                "// Reject changed fields before the world is touched or a backup is chosen.",
                "bool UMS_AutoCheckFields(bool testConds,bool runActions) {",
                *([f'    if (runActions && UMS_LoadString("MapRevision42")!="" && UMS_LoadString("MapRevision42")!="{revision}") {{',
                   '        DataTableSetString(true,"UMS.Block","Different map revision"); return false;',
                   '    }'] if revision else []),
                f'    if (runActions && UMS_LoadString("Bindings19")!="{schema}") {{',
                '        DataTableSetString(true,"UMS.Block","Incompatible map field layout");',
                "        return false;",
                "    }",
                "    return true;",
                "}",
            ]
        )
        callbacks.bind(24, "UMS_AutoCheckFields")
    if cinema:
        callbacks.bind(21, "UMS_FilmHold")
        callbacks.bind(22, "UMS_FilmReleaseHold")
        callbacks.install.append('UMS_OnLoaded(TriggerCreate("UMS_FilmResume"));')
    template = galaxy("Lifecycle")
    lines.append(template if lifecycle is not None else callbacks.render(template))
    # Omit unused local variables from small adapters.
    for index, line in enumerate(lines):
        if line.startswith("void UMS_Auto") and line.endswith("() {"):
            end = lines.index("}", index + 1)
            for j in range(index + 1, end):
                local = re.fullmatch(r"    (?:int|string) (\w+);", lines[j])
                if local and not re.search(
                    r"\b" + local[1] + r"\b", " ".join(lines[j + 1 : end])
                ):
                    lines[j] = ""
    return "\n".join(lines).replace("@FIELDS", summary), "\n".join(report) + "\n"


def window_templates(code):
    """Extract timer-window builders whose arguments are stable across map restarts."""
    table = {}
    lines = code.splitlines()
    for i, line in enumerate(lines[:-1]):
        if not line.strip().startswith("TimerWindowCreate("):
            continue
        field = re.fullmatch(
            r"\s*(" + PATH + r")\s*=\s*TimerWindowLastCreated\(\);", lines[i + 1]
        )
        if not field:
            continue
        path = field[1]
        args = arguments(line.strip()[18:-2])
        if len(args) != 4 or not re.fullmatch(PATH, args[0]):
            continue
        body = [line.strip(), lines[i + 1].strip()]
        for x in lines[i + 2 : i + 16]:
            if x.strip() in ("}", "return true;") or "TimerWindowCreate(" in x:
                break
            if re.match(
                r"\s*TimerWindow(?:Set\w+|ShowBorder|ShowProgressBar)\(", x
            ) and (path in x or "TimerWindowLastCreated()" in x):
                body.append(x.strip())
        template = " ".join(body).replace(
            path + "=TimerWindowLastCreated()", path + " = TimerWindowLastCreated()"
        )
        for j, index in enumerate(re.findall(r"\[(\w+)\]", path)):
            template = re.sub(r"\b" + index + r"\b", "i" + str(j), template)
        if re.search(
            r"\b(?:lv_|auto|Event|Trigger|Random|gf_)\w+",
            re.sub(r"gv_\w+(?:\.\w+|\[\w+\])*", "", clean(template)),
        ):
            continue
        if shape(path) in table and table[shape(path)] != template:
            table[shape(path)] = None
        else:
            table[shape(path)] = template
    return table


def dialog_templates(code):
    """Extract plain GUI construction blocks. Reject callbacks, waits and mission side effects."""
    builders = {}
    for m in re.finditer(
        r"^bool gt_\w+_Func\s*\([^;]*?\)\s*\{(.*?)^\}", code, re.MULTILINE | re.DOTALL
    ):
        prefix, _, actions = m[1].partition("// Actions")
        match = re.search(
            r"(?m)^    DialogCreate\(.*?\);\s+("
            + PATH
            + r")\s*=\s*DialogLastCreated\(\);",
            actions,
        )
        if not match or "[" in match[1]:
            continue
        prefix = prefix.split("// Conditions")[0]
        if re.search(r"=\s*\w+\s*\(", clean(prefix)):
            continue
        block = []
        for line in actions[match.start() :].splitlines():
            text = line.strip()
            if not text:
                continue
            if re.match(
                r"(?:Dialog(?:Control)?(?:Create|Set|Fade)|libNtve_gf_(?:Create|Set)DialogItem|for\s*\(|\}|(?:lv_|auto)\w+\s*[+-]?=)",
                text,
            ) or re.fullmatch(
                PATH + r"\s*=\s*Dialog(?:Control)?LastCreated\(\);", text
            ):
                block.append(line)
            else:
                break
        recipe = "\n".join(block)
        if recipe.count("{") != recipe.count("}") or recipe.count("DialogCreate(") != 1:
            continue
        if re.search(
            r"\b(?:gf_|Event|Trigger|Random|UnitCreate|PlayerModify)\w*\(",
            clean(recipe),
        ):
            continue
        builders[match[1]] = prefix + recipe.replace(
            "DialogControlFadeTransparency(", "UMSX_Fade("
        )
    return builders
