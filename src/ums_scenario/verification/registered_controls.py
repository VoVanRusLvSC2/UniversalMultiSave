"""Check registered slots across preflight, owned reconstruction and layout drain."""
import re
from collections import Counter

from ..presentation import binding_key


def verify_sequences(rows):
    if not any(row.startswith("RetainedLabel50\t") for row in rows):
        return
    counts = Counter(rows)
    bindings = Counter((r[2],r[3].split(".",1)[0]) for row in rows
                       if row.startswith("Supported\ttrigger\t") for r in [row.split("\t",3)])
    seen = set()
    for entry in rows:
        if not entry.startswith("RetainedLabel50\t"):
            continue
        _,role,path,parent,*steps = entry.split("\t")
        contract = f"{path}\t{parent}\tc_triggerControlTypeLabel\tRaw48\tDialogControlSetVisible"
        if (role!="Control" or path in seen or len(steps)<2 or len(set(steps))!=len(steps)
                or counts[f"BuilderControl49\tControl\t{contract}"]!=1
                or counts[f"SplitChild48\tControl\t{path}\t{parent}"]!=1):
            raise ValueError(f"Incomplete retained publication sequence for {path}")
        seen.add(path)
        for step in steps:
            callback, handle = step.split(":")
            detail = f"Single startup binding {callback}, TriggerAddEventPlayerPropChange"
            if bindings[handle,detail]!=1:
                raise ValueError(f"Unverified retained publication for {path} in {callback}")


def _families(report, covered, role="Control"):
    """Literal expansion is complete only with an exact proof of all other cells."""
    result = set()
    for line in report:
        if not line.startswith(f"VacantSlot48\t{role}\t"):
            continue
        _, _, path, guard = line.split("\t")
        cells = guard.replace(" ", "").split("&&")
        if not path.endswith("[i0]") or not all(re.fullmatch("i0!=[0-9]+", cell) for cell in cells):
            continue
        required = {path[:-4] + "[" + cell[4:] + "]" for cell in cells}
        if required and required <= covered:
            result.add(path)
    return result


def describe(report, profiles):
    candidates = {line.split("\t")[2]: i for i, line in enumerate(report)
                  if line.startswith("Partial\tControl\t") and "\tAST registered instances." in line}
    for path in _families(report, profiles.keys()):
        if path in candidates:
            details = report[candidates[path]].split("instances. ",1)[1].split(". ",1)[0]
            report[candidates[path]] = (
                f"Supported\tControl\t{path}\tRegistered stock control. {details}. All literal cells checked. "
                "Vacant slots guarded. Text payload presence only. Fade interpolation approximate.")
    for path, (native, parent, effects) in sorted(profiles.items()):
        # Literal cells are checked individually, but only a complete declaration
        # can receive a new verdict. Never assume that unclaimed cells are vacant.
        report.append(f"RegisteredControl49\tControl\t{path}\t{parent}\t{native}\t{effects}")
        if path in candidates:
            details = report[candidates[path]].split("instances. ",1)[1].split(". ",1)[0]
            report[candidates[path]] = (
                f"Supported\tControl\t{path}\tRegistered stock control. {details}. Owned factory, seat properties "
                "and placement checked. Text payload presence only. Fade interpolation approximate.")


def describe_windows(report, profiles):
    covered = profiles.keys() | _families(report, profiles.keys(), "Dialog")
    for i, line in enumerate(report):
        if line.startswith("Partial\tDialog\t") and "\tAST registered instances." in line:
            path = line.split("\t")[2]
            if path in covered:
                report[i] = (f"Supported\tDialog\t{path}\tRegistered window surface. Owned factory, layout, "
                             "routing, flags and per-seat visibility checked. Children assessed separately.")
    for path, effects in sorted(profiles.items()):
        report.append(f"RegisteredWindow49\tDialog\t{path}\t{effects}")


def verify(stream, ends, rows):
    from .variant_panels import verify as verify_variants
    verify_variants(stream, ends, rows)
    windows = {}
    from ..parser.lexer import tokens
    empty = {}
    claimed = {r.split("\t")[2] for r in rows if r.startswith("Supported\tDialog\t")
               and "\tRegistered window surface." in r}
    for line in rows:
        if not line.startswith("RegisteredWindow49\t"):
            continue
        _, role, path, effects = line.split("\t")
        key = '"' + binding_key(path, role) + '"'
        if role != "Dialog" or not effects or ("UMSX_Prepare", key) in windows:
            raise ValueError(f"Bad registered dialog {path}")
        if f"WidgetPreflight\tDialog\t{path}\t-" not in rows:
            raise ValueError(f"Missing registered window factory preflight {path}")
        claimed.discard(path)
        empty["UMS_AutoSave", key] = path
        empty["UMS_AutoPrepareFields", key] = path
        windows["UMSX_Prepare", key] = f"k,{path},false"
        windows["UMS_AutoCheckFields", key] = "k,0,true"
    literals = {r.split("\t")[2] for r in rows if r.startswith("RegisteredWindow49\tDialog\t")}
    hosts = relative_checks(rows, literals)
    if claimed - _families(rows, literals, "Dialog"):
        raise ValueError("Missing registered dialog evidence")
    entries = [line.split("\t") for line in rows if line.startswith("RegisteredControl49\t")]
    supported = {line.split("\t")[2] for line in rows if line.startswith("Supported\tControl\t")
                 and "\tRegistered stock control." in line}
    built = [r.split("\t") for r in rows if r.startswith("BuilderControl49\t")]
    from .mixed_controls import verify as verify_mixed
    verify_sequences(rows)
    mixed = verify_mixed(rows, built)
    built_supported = {line.split("\t")[2] for line in rows if line.startswith("Supported\tControl\t")
                       and "\tBuilder stock control." in line}
    refresh_meters = verify_refresh_meters(rows,built)
    built_supported.update(refresh_meters)
    cursor={r.split("\t")[2] for r in rows if r.startswith("CursorGuard49\t")}
    branches = {}
    for entry in rows:
        if not entry.startswith("BranchOwner49\t"):
            continue
        _, role, child, parent, helper, calls, maker, effects = entry.split("\t")
        kind = maker.removeprefix("libNtve_gf_CreateDialogItem")
        if (role != "Control" or not helper or child in branches or int(calls)<2
                or kind not in {"Button", "Image"} or maker!="libNtve_gf_CreateDialogItem"+kind
                or effects not in {"DialogControlSetVisible","DialogControlSetEnabled,DialogControlSetVisible"}):
            raise ValueError(f"Invalid branch factory for {child}")
        branches[child] = (parent,"c_triggerControlType"+kind,effects)
    cursor.update(branches)
    built_supported.update(r.split("\t")[2] for r in rows if r.startswith("Partial\tControl\t")
                           and "\tBuilder stock control." in r and r.split("\t")[2] in cursor)
    if not windows and not entries and not supported and not built and not built_supported:
        # Anonymous artwork has no named child to trigger the staged checks.
        from .private_windows import verify as verify_private
        verify_private([token.text for token in stream], ends, rows)
        return
    positions = {line.split("\t")[2] for line in rows if line.startswith("OwnedPosition\tControl\t")}
    links = {line.split("\t")[2]:line.split("\t")[3] for line in rows if line.startswith("WidgetPreflight\t")}
    pending = {}
    pointer=Counter(r.split("\t")[2] for r in rows if r.startswith("RegisteredPointer49\tControl\t"))
    checked={r.split("\t")[2] for r in rows if r.startswith("RegisteredChecked49\tControl\t")}
    selections = {r.split("\t")[2] for r in rows if r.startswith("RegisteredSelection50\tControl\t")}
    writers = {r.split("\t")[2] for r in rows if r.startswith("ListWriters50\tControl\t")}
    if selections & writers:
        raise ValueError("Ambiguous list binding")
    selections |= writers & {r[2] for r in entries}
    if selections != {r[2] for r in entries if r[4] in {"c_triggerControlTypePulldown","c_triggerControlTypeListBox"}}:
        raise ValueError("Missing or mismatched registered list route")
    for _, role, child, parent, native, effects in entries:
        if (effects.startswith("pointer:") != bool(pointer[child]) or
                (pointer[child] and (native not in {"c_triggerControlTypeButton","c_triggerControlTypeEditBox"} or
                                     not effects.startswith(f"pointer:{pointer[child]}:")))):
            raise ValueError(f"Missing or mismatched pointer route for {child}")
        if (native=="c_triggerControlTypeCheckBox") != (child in checked):
            raise ValueError(f"Missing or mismatched registered check route for {child}")
        if (role != "Control" or not effects or child not in positions or links.get(child)!=parent
                or links.get(parent)!="-" or native not in {"c_triggerControlType"+t for t in ("Label","Image","Button","CheckBox","EditBox","ListBox","Pulldown")}):
            raise ValueError(f"Incomplete registered factory for {child}")
        supported.discard(child)
        key = '"' + binding_key(child, role) + '"'
        if ("UMSX_Prepare", key) in pending:
            raise ValueError(f"Duplicate registered factory for {child}")
        pending["UMSX_Prepare", key] = f"k,{child},{parent},{native},false"
        pending["UMS_AutoCheckFields", key] = f"k,0,0,{native},true"
    supported -= _families(rows, {e[2] for e in entries})
    if supported:
        raise ValueError("Missing registered control evidence")
    from .graph_controls import verified_routes
    routes = verified_routes(rows)
    for row in rows:
        if row.startswith("BuilderEvent49\t"):
            _, role, child, fn = row.split("\t")
            if role != "Control" or child not in built_supported or (child,fn) not in routes:
                raise ValueError(f"Unverified builder listener {child} in {fn}")
    checkboxes = {r.split("\t")[2] for r in rows if r.startswith("BuilderCheckbox49\tControl\t")
                  and r.endswith("\tlibNtve_gf_CreateDialogItemCheckBox")}
    anchors = {}
    grids = {}
    siblings = {}
    presets = set()
    for row in rows:
        if row.startswith("BuilderAnchor49\t"):
            _, role, child, target = row.split("\t")
            if role!="Control" or child in siblings:
                raise ValueError("Invalid sibling claim")
            siblings[child] = target
        if row.startswith("WindowPreset\t"):
            _, parent, _, _, pairs = row.split("\t")
            presets.update((parent, pair) for pair in pairs.split(","))
    roots = {(child,parent) for _,_,child,parent,_,codec,effects in built
             if codec=="Child" and "DialogControlSetPositionRelative" not in effects.split(",")}
    builders = {}
    literal = {}
    claims = {}
    for line in rows:
        if line.startswith(("ChildPresence48\tControl\t","ProjectedChild48\tControl\t","SplitChild48\tControl\t")):
            route, _, field, owner = line.split("\t")
            if field in claims:
                raise ValueError(f"Duplicate parent route for {field}")
            claims[field] = (route, owner)
    from ..analysis.list_plan import TYPES, REQUIRED, ALLOWED, DYNAMIC
    child_lists = {}
    for _, role, child, parent, native, codec, effects in built:
        route, owner = claims.get(child, (None, None))
        if child in branches and (route!="SplitChild48" or codec!="Raw48"
                                  or branches[child]!=(parent,native,effects)):
            raise ValueError(f"Branch factory mismatch for {child}")
        routes = {"ChildPresence48"} if codec=="Child" else {"ProjectedChild48","SplitChild48"}
        if native in TYPES:
            allowed_list = DYNAMIC if child in writers else ALLOWED
            if (codec!="Child" or "[" in child or not REQUIRED <= set(effects.split(",")) <= allowed_list
                    or any(line.startswith(f"BuilderEvent49\tControl\t{child}\t") for line in rows)):
                raise ValueError(f"Unverified stock list properties for {child}")
            child_lists[child] = native
        if native=="c_triggerControlTypeProgressBar" and child not in refresh_meters:
            from .graph_controls import covered_operations
            writes=set(effects.split(","))
            allowed=covered_operations("ProgressBar",["DialogControlCreate"],{"libNtve_gf_SetDialogItemFillColor"})
            from ..analysis.control_plan import METER_SETUP, METER_ALLOWED
            if codec=="Raw48":
                if ("[" in child or not METER_SETUP <= writes <= METER_ALLOWED or
                        any(line.startswith(f"BuilderEvent49\tControl\t{child}\t") for line in rows)):
                    raise ValueError(f"Unverified projected progress properties for {child}")
            elif codec!="Child" or not {"DialogControlSetPosition","DialogControlSetSize"}<=writes<=allowed:
                raise ValueError(f"Unverified progress properties for {child}")
        if (role != "Control" or codec not in {"Child","Raw48"} or not effects or child not in built_supported
                or owner!=parent or route not in routes
                or f"StockPosition\tControl\t{child}" not in rows
                or (child in checkboxes) != (native=="c_triggerControlTypeCheckBox")
                or child not in mixed and child not in child_lists and native not in {"c_triggerControlType"+t for t in ("Label","Image","Button","CheckBox","ProgressBar")}):
            raise ValueError(f"Incomplete parent builder for {child}")
        built_supported.remove(child)
        key = '"' + binding_key(child, role) + '"'
        if "DialogControlSetPositionRelative" in effects.split(","):
            target = siblings.pop(child, None)
            if codec=="Raw48":
                from ..analysis.ui_graph import grid_key
                if (not target or target==child or claims.get(target) not in {
                        ("SplitChild48",parent),("ProjectedChild48",parent)} or
                        native!="c_triggerControlTypeImage" or target.count("[")!=child.count("[") or
                        f"LiveControl48\tControl\t{target}\t{parent}\tc_triggerControlTypeButton" not in rows):
                    raise ValueError(f"Unverified grid sibling for {child}")
                grids["UMSX_Prepare", key] = f'k,{grid_key(target)},{target},false'
                grids["UMS_AutoCheckFields", key] = f'k,{grid_key(target)},0,true'
            elif (codec!="Child" or (target,parent) not in roots or
                    (parent,f"{child}>{target}") not in presets):
                raise ValueError(f"Unverified builder sibling for {child}")
            if codec=="Child":
                stamp = binding_key(target, role)
                anchors["UMSX_Prepare", key] = f'k,"{stamp}",{target},false'
                anchors["UMS_AutoCheckFields", key] = f'{key},"{stamp}",0,true'
        projected = str(codec=="Raw48").lower()
        builders["UMSX_Prepare", key] = f"k,{child},{parent},{native},false,{projected}"
        if codec=="Raw48":
            builders["UMS_AutoCheckFields", key] = f"k,0,0,{native},true,true"
        else:
            literal[key] = f"{key},0,0,{native},true,false"
    if built_supported:
        raise ValueError("Missing parent builder evidence")
    words = [token.text for token in stream]
    if hosts or "UMSF50_RelativeHost" in words:
        from ..templates import galaxy
        expected = [t.text for t in tokens(galaxy("RelativeHost50"))]
        starts = [i-1 for i, word in enumerate(words) if word == "UMSF50_RelativeHost" and words[i-1] == "bool"]
        if not hosts or len(starts) != 1 or words[starts[0]:starts[0]+len(expected)] != expected:
            raise ValueError("Changed relative dialog guard")
    list_guards = {'"'+binding_key(r[2],"Control")+'"':f"k,{r[2]},{r[4]}" for r in entries if r[2] in selections}
    # Shared fields publish a scanned handle under a presence guard. They
    # use the same capture routine as direct registered fields.
    shared_lists = {}
    for line in rows:
        if line.startswith("SharedList50\t"):
            _, _, field, _, kind, _ = line.split("\t")
            key = '"' + binding_key(field, "Control") + '"'
            if key in list_guards or key in shared_lists:
                raise ValueError(f"Duplicate list capture {field}")
            shared_lists[key] = "k,p," + kind
    for field, kind in child_lists.items():
        key = '"'+binding_key(field, "Control")+'"'
        if key in list_guards or key in shared_lists:
            raise ValueError(f"Duplicate list capture {field}")
        shared_lists[key] = "k," + field + "," + kind
    if selections or child_lists or writers or any(r.startswith(("BuilderRows50\t","ListLayout50\t")) for r in rows):
        from ..templates import galaxy
        guard = "".join(t.text for t in tokens(galaxy("RegisteredList50")))
        if "".join(words).count(guard)!=1:
            raise ValueError("Changed registered list capture")
        from .list_controls import verify_rows
        verify_rows(words, rows, selections, child_lists)
    from .branch_order import verify_runs
    verify_runs(words, ends, rows, built)
    from .staged_children import verify_staged
    verify_staged(words, ends, rows, built)
    from .selector_arrays import verify_selectors
    verify_selectors(words, ends, rows, built)
    for i, fn in enumerate(words):
        if fn not in ("UMSX_Prepare","UMS_AutoCheckFields","UMS_AutoSave","UMS_AutoPrepareFields") or words[i+1:i+2]!=["("]:
            continue
        start = ends[i+1]+1
        if words[start]!="{":
            continue
        key = None
        for j in range(start+1, ends[start]):
            if words[j-1]=="=" and words[j].startswith('"A'):
                key = words[j]
            if words[j]=="UMSF50_ListCapture":
                args = "".join(words[j+2:ends[j+1]])
                if key in shared_lists:
                    expected = shared_lists.pop(key)
                    variable = [t.text for t in tokens(expected.split(",")[1])]
                    width = len(variable)+6
                    if (fn!="UMS_AutoSave" or expected!=args
                            or words[j-width:j]!=["if","(",*variable,">","0",")","{"]
                            or words[ends[j+1]+1:ends[j+1]+3]!=[";","}"]):
                        raise ValueError("Changed shared list capture target")
                elif fn!="UMS_AutoSave" or list_guards.pop(key,None)!=args or words[j-1]!=";":
                    raise ValueError("Changed registered list capture target")
            if words[j] in ("UMSF49_SaveEmptyWindow", "UMSF49_EmptyWindow"):
                path = empty.pop((fn,key), None)
                args = "".join(words[j+2:ends[j+1]])
                if not path:
                    raise ValueError(f"Unknown empty window binding in {fn}")
                if fn=="UMS_AutoSave":
                    valid = words[j]=="UMSF49_SaveEmptyWindow" and args=="k,"+path
                else:
                    n = len(list(tokens(path)))
                    valid = (words[j]=="UMSF49_EmptyWindow" and args=="k" and words[j-1]=="="
                             and "".join(words[j-1-n:j-1])==path)
                if not valid:
                    raise ValueError(f"Wrong empty window binding for {path}")
            if fn in ("UMS_AutoSave","UMS_AutoPrepareFields"):
                continue
            if words[j]=="UMSF50_RelativeHost":
                args = "".join(words[j+2:ends[j+1]])
                close = ends[j+1]
                if (fn != "UMS_AutoCheckFields" or words[j-3:j] != ["if","(","!"]
                        or words[close+1:close+7] != [")","{","return","false",";","}"]
                        or hosts.pop(key, None) != args):
                    raise ValueError("Invalid relative dialog preflight")
            if words[j]=="UMSF49_WindowSurface":
                args = "".join(words[j+2:ends[j+1]])
                if fn == "UMSX_Prepare" and "UMSX_EndLayout" not in words[start:j]:
                    raise ValueError("Premature registered window check")
                if words[j-1] != "!" or windows.pop((fn,key), None) != args:
                    raise ValueError(f"Wrong registered dialog check in {fn}")
            if words[j]=="UMSF49_GridAnchor":
                args = "".join(words[j+2:ends[j+1]])
                if (words[j-3:j]!=["if","(","!"] or grids.pop((fn,key), None)!=args
                        or (fn=="UMSX_Prepare" and "UMSX_EndLayout" not in words[start:j])):
                    raise ValueError(f"Wrong grid sibling check in {fn}")
            if words[j]=="UMSF49_BuilderAnchor":
                args = "".join(words[j+2:ends[j+1]])
                token = key if fn=="UMSX_Prepare" else words[j+2]
                if (words[j-3:j]!=["if","(","!"] or anchors.pop((fn,token), None)!=args
                        or (fn=="UMSX_Prepare" and "UMSX_EndLayout" not in words[start:j])):
                    raise ValueError(f"Wrong sibling check in {fn}")
            if words[j]=="UMSF49_Built":
                args = "".join(words[j+2:ends[j+1]])
                if fn=="UMS_AutoCheckFields" and words[j+2].startswith('"'):
                    expected = literal.pop(words[j+2], None)
                else:
                    expected = builders.pop((fn,key), None)
                if expected!=args or words[j-1]!="!":
                    raise ValueError(f"Wrong parent builder check in {fn}")
            if words[j]!="UMSF49_Registered":
                continue
            args = "".join(words[j+2:ends[j+1]])
            if words[j-1]!="!" or pending.pop((fn,key), None)!=args:
                raise ValueError(f"Wrong registered control check in {fn}")
    if list_guards or shared_lists:
        raise ValueError("Missing registered list capture")
    if hosts:
        raise ValueError("Missing relative dialog preflight")
    if empty or windows or pending or builders or literal or grids or anchors or siblings:
        raise ValueError("Missing registered control check")


def verify_refresh_meters(rows, built):
    """Refresh may be replayed only through the seat journal and family history."""
    from ..analysis.control_plan import ControlPlan, retained_meter
    meters = {}
    for entry in rows:
        if not entry.startswith("RefreshMeter50\t"):
            continue
        _, role, name, parent = entry.split("\t")
        evidence = [row for row in built if row[2:4] == [name, parent]]
        if role!="Control" or name in meters or len(evidence)!=1:
            raise ValueError(f"Unverified retained meter {name}")
        _, _, _, _, native, codec, actions = evidence[0]
        writes = actions.split(",")
        plan = ControlPlan.from_effects(name, native, (["DialogControlCreate"],writes,[],[],writes))
        if codec!="Child" or not retained_meter(plan):
            raise ValueError(f"Incomplete meter initialization {name}")
        history = [r for r in rows if r.startswith(f"FamilyHistory50\tDialog\t{parent}\t")]
        if history and (len(history)!=1 or name not in history[0].split("\t")[3].split(",")):
            raise ValueError(f"Orphaned retained meter {name}")
        verdict = (f"Supported\tControl\t{name}\tRetained progress range." if history else
                   f"Partial\tControl\t{name}\tMeter properties checked. Generation history pending.")
        if sum(r.startswith(verdict) for r in rows)!=1:
            raise ValueError(f"Incorrect meter coverage {name}")
        meters[name] = parent
    return meters


def relative_checks(rows, windows):
    edges = Counter(tuple(row.split("\t")[2:]) for row in rows
                    if row.startswith("RelativeWindow48\tDialog\t"))
    guards = Counter(tuple(row.split("\t")[2:]) for row in rows
                     if row.startswith("RelativeHost50\tDialog\t"))
    expected = Counter({edge: count for edge, count in edges.items() if edge[1] in windows})
    if guards != expected:
        raise ValueError("Missing relative dialog ownership evidence")
    result = {}
    for (child, parent), count in guards.items():
        key = '"' + binding_key(child, "Dialog") + '"'
        if count != 1 or key in result or child not in windows or child == parent:
            raise ValueError("Ambiguous relative dialog host")
        result[key] = 'k,"' + binding_key(parent, "Dialog") + '"'
    return result
