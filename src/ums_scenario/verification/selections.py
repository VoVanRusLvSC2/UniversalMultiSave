"""Audit selection references against the packed save, preflight and replay code."""
import re

from ..presentation import binding_key


def verify_selections(stream, ends, rows):
    claims = {}
    pages = set()
    roots = {row.split("\t")[2] for row in rows if row.startswith("WindowSlots50\tDialog\t")}
    raw = {}
    for row in rows:
        if row.startswith("LiveControl48\t"):
            _, _, child, _, kind = row.split("\t")
            raw[child] = kind
        if row.startswith(("SelectionBinding48\t", "DialogSelection50\t")):
            _, field, owner, dialog = row.split("\t")
            if row.startswith("DialogSelection50"):
                if owner not in roots or dialog != "-":
                    raise ValueError(f"Unverified dialog selection owner for {field}")
                pages.add(field)
            key = '"' + binding_key(field, "Dialog" if field in pages else "Control") + '"'
            if key in claims:
                raise ValueError(f"Two selection plans for {field}")
            claims[key] = (field, owner, dialog)
    if not claims:
        return 0
    phases = ("UMS_AutoSave", "UMS_AutoCheckFields", "UMS_AutoPrepareFields")
    words = [token.text for token in stream]
    sections = {}
    positions = {}
    helpers = {}
    for i, word in enumerate(words):
        if word.startswith("UMSF48_Selected") and words[i-1] == "bool" and words[i+1:i+2] == ["("]:
            brace = ends[i+1]+1
            if words[brace] == "{":
                helpers[word] = "".join(words[brace:ends[brace]])
    for i, fn in enumerate(words):
        if fn not in phases or words[i+1:i+2] != ["("]:
            continue
        brace = ends[i+1] + 1
        if words[brace] != "{":
            continue
        start = None
        for j in range(brace+1, ends[brace]+1):
            if j != ends[brace] and not (words[j-1] == "=" and words[j].startswith('"A')):
                continue
            if start is not None:
                marker = fn, words[start]
                if marker in sections:
                    raise ValueError(f"Duplicate selection route {marker}")
                block = "".join(words[start+1:j])
                sections[marker] = re.sub(r"\bumsLocal_(k|mask|p|(?:i|slot)\d+)_*\b", r"\1", block)
            if j != ends[brace]:
                positions[fn, words[j]] = j
            start = j if words[j] in claims else None
    for key, (field, owner, dialog) in claims.items():
        save, check, replay = (sections.get((fn, key), "") for fn in phases)
        target = owner.replace("[i", "[slot")
        if (f"{target}=={field}" not in save or 'UMS_SaveInt(k+"Alias",1)' not in save
                or 'UMS_SaveInt(k+"Peer"+IntToString(mask),-1)' not in save):
            raise ValueError(f"Missing selection capture for {field}")
        if 'UMSF48_CheckSelection(k,UMS_LoadInt(k+"Alias"),' not in check:
            raise ValueError(f"Missing selection preflight for {field}")
        if f"{field}={target};" not in replay or 'UMS_LoadInt(k+"Peer"+IntToString(mask))' not in replay:
            raise ValueError(f"Missing selection replay for {field}")
        if field in pages:
            prefix = binding_key(owner, "Dialog")
            indices = "".join('+"_"+IntToString(' + slot + ')' for slot in re.findall(r"\[(slot\d+)\]", target))
            helper = "UMSF48_Selected" + prefix
            expected = f'!UMS_LoadBool("{prefix}"{indices}+"Live")'
            if (check.count(helper+"(k)") != 1 or expected not in helpers.get(helper, "")
                    or check.index("UMSF48_CheckSelection(") > check.index(helper+"(k)")
                    or f'UMS_SaveInt(k+"Empty50",{field});' not in save
                    or '"I"+k+"Empty50"' not in check or f'{field}=UMS_LoadInt(k+"Empty50");' not in replay
                    or positions.get((phases[2], '"'+prefix+'"'), len(words)) >= positions[phases[2], key]):
                raise ValueError(f"Missing dialog reference proof for {field}")
        if dialog != "-":
            prefix = binding_key(owner, "Control")
            indices = "".join('+"_"+IntToString(' + slot + ')' for slot in re.findall(r"\[(slot\d+)\]", target))
            if owner in raw:
                helper = "UMSF48_Selected" + prefix
                expected = f'UMS_LoadInt("{prefix}"{indices}+"Raw48")!={raw[owner]}+2'
                if (check.count(helper+"(k)") != 1 or expected not in helpers.get(helper, "")
                        or check.index("UMSF48_CheckSelection(") > check.index(helper+"(k)")):
                    raise ValueError(f"Missing selection target preflight for {field}")
                if positions.get((phases[2], '"'+prefix+'"'), len(words)) >= positions[phases[2], key]:
                    raise ValueError(f"Selection precedes construction for {field}")
            dialog = dialog.replace("[i", "[slot")
            guard = f'UMSF48_SelectionOwner("{prefix}"{indices},{target},{dialog})'
            if replay.count(guard) != 1 or replay.index(guard) > replay.index(f"{field}={target};"):
                raise ValueError(f"Missing selection owner guard for {field}")
    return len(claims)
