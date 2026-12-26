"""Verify the writer half of each observed UI binding after packaging."""
from ..parser.lexer import pairs, tokens
from ..presentation import binding_key


def _check_assignment(words, ends, call, path, kind):
    """Match the key axes with the destination, even inside a resumed worker."""
    key = words[call + 2]
    cursor = call + 3
    target = []
    for token in tokens(path):
        value = token.text
        if target and target[-1] == "[" and not value.isdecimal():
            if words[cursor:cursor + 5] != ["+", '"_"', "+", "IntToString", "("]:
                raise ValueError(f"Missing UI coordinate for {path}")
            end = ends[cursor + 4]
            target.extend(words[cursor + 5:end])
            cursor = end + 1
        else:
            target.append(value)
    target.append("=")
    if words[call-len(target):call] != target:
        raise ValueError(f"Incorrect UI assignment for {path}")
    control = kind == "Control"
    if words[cursor:cursor+3] != [",", str(control).lower(), ","]:
        raise ValueError(f"Incorrect UI type for {path}")
    prefix = "UMSL47_DialogControl" if control else "UMSL47_Dialog"
    factories = {prefix + "Create", prefix + "LastCreated"}
    if control:
        factories.update(prefix + suffix for suffix in (
            "CreateFromTemplate", "CreateInPanel", "CreateInPanelFromTemplate"))
    if (words[cursor+3] not in factories or words[cursor+4] != "("
            or ends[cursor+4]+1 != ends[call+1]):
        raise ValueError(f"Untracked constructor for {path} ({key})")


def verify_observed_claims(sources, rows):
    expected = {}
    branches = {}
    cells = {}
    for row in rows:
        if row.startswith("ObservedCell48\t"):
            _,kind,path,count = row.split("\t")
            key = '"' + binding_key(path,kind) + '"'
            if kind!="Dialog" or key in cells or not count.isdecimal() or int(count)<1:
                raise ValueError(f"Invalid observed cell {path}")
            cells[key] = int(count)
        if row.startswith("BranchClaim48\t"):
            _, kind, path, count = row.split("\t")
            key = '"' + binding_key(path, kind) + '"'
            if kind != "Control" or key in branches or not count.isdecimal() or int(count)<1:
                raise ValueError(f"Invalid branch count for {path}")
            branches[key] = int(count)
        if row.startswith(("DirectClaim48\t","GuardedClaim48\t")):
            _, kind, path, _ = row.split("\t", 3)
            key = '"' + binding_key(path, kind) + '"'
            if key in expected or kind not in {"Dialog", "Control"}:
                raise ValueError(f"Invalid UI claim entry for {path}")
            expected[key] = path, kind
    for row in rows:
        if row.startswith("PanelRoot49\t"):
            _, _, _, host = row.split("\t")
            key = '"' + binding_key(host,"Dialog") + '"'
            if expected.setdefault(key,(host,"Dialog"))!=(host,"Dialog"):
                raise ValueError(f"Conflicting panel dialog {host}")
    found = set()
    wait_sites = {r.split("\t")[1] for r in rows if r.startswith("WindowRecipe49\t")}
    for source in sources:
        if "UMSL47_Claim" not in source:
            continue
        stream = list(tokens(source))
        from .widget_factory import separate_window_claims
        words = (separate_window_claims(stream, wait_sites) if wait_sites and "UMSW49_PrepareWindow" in source
                 else [token.text for token in stream])
        ends = pairs(stream)
        for i, word in enumerate(words):
            if word != "UMSL47_Claim" or i+2 >= len(words):
                continue
            key = words[i+2]
            if key in branches:
                # The getter must execute before the branch closes. On
                # fallthrough the map may read an unrelated LastCreated.
                if (words[i-2:i] != [")", ";"] or
                        words[i+3:i+11] != [",","true",",","UMSL47_DialogControlLastCreated","(",")",")",";"]):
                    raise ValueError(f"Detached branch stamp {key}")
                creator = words[ends[i-2]-1].removeprefix("UMSX_")
                if creator not in {"libNtve_gf_CreateDialogItem"+suffix for suffix in
                                   ("Label","Image","Button","CheckBox")}:
                    raise ValueError(f"Unverified branch creator {key}")
                branches[key] -= 1
                continue
            if key not in expected:
                continue
            _check_assignment(words, ends, i, *expected[key])
            if key in cells:
                cells[key]-=1
            found.add(key)
    if any(cells.values()):
        raise ValueError("Missing or repeated observed cell claim")
    if found != expected.keys():
        raise ValueError(f"Missing observed UI claims {sorted(expected.keys() - found)}")
    if any(branches.values()):
        raise ValueError("Missing or repeated branch stamps")
    return len(found) + len(branches)


def verify_guarded_transfers(stream, rows):
    """Match both directions to the stamped field, including the absent branch."""
    import re
    from .key_windows import key_windows

    targets = {}
    for row in rows:
        if row.startswith("ObservedCell48\t"):
            _, category, path, _ = row.split("\t")
            key = '"' + binding_key(path, category) + '"'
            if category!="Dialog" or key in targets or not re.search(r"\[[0-9]+\]$",path):
                raise ValueError(f"Invalid observed window {path}")
            targets[key] = (path,"")
        if row.startswith("GuardedClaim48\t"):
            _, category, path, parent = row.split("\t")
            key = '"' + binding_key(path, category) + '"'
            if category != "Control" or key in targets or not parent:
                raise ValueError(f"Invalid guarded widget {path}")
            targets[key] = (path, parent)
    if not targets:
        return 0
    windows = key_windows(stream, targets, 96 + 4 * max(len(p)+len(h) for p,h in targets.values()))
    for key, (path, parent) in targets.items():
        suffix = "".join('+"_"+IntToString('+axis+')' for axis in re.findall(r"\[(i\d+)\]", path))
        for save in ("true", "false"):
            if parent:
                expected = (f"{key}{suffix};if(UMSL48_OwnsChild(k,{path},{parent})){{"
                            f"UMSL_Widget(k,{path},{parent},true,{save});}}else{{"
                            f"UMSL_Widget(k,0,0,true,{save});}}")
            else:
                expected = (f"{key};if(UMSL47_Owns(k,false,{path})){{"
                            f"UMSL47_Widget(k,{path},false,{save});}}else{{"
                            f"UMSL47_Widget(k,0,false,{save});}}")
            if sum(body.startswith(expected) for body in windows[key]) != 1:
                raise ValueError(f"Invalid guarded transfer {path} save={save}")
    return len(targets)
