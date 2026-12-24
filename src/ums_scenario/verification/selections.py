"""Audit selection references against the packed save, preflight and replay code."""
import re

from ..presentation import binding_key


def verify_selections(stream, ends, rows):
    claims = {}
    for row in rows:
        if row.startswith("SelectionBinding48\t"):
            _, field, owner, dialog = row.split("\t")
            key = '"' + binding_key(field, "Control") + '"'
            if key in claims:
                raise ValueError(f"Two selection plans for {field}")
            claims[key] = (field, owner, dialog)
    if not claims:
        return 0
    phases = ("UMS_AutoSave", "UMS_AutoCheckFields", "UMS_AutoPrepareFields")
    words = [token.text for token in stream]
    sections = {}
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
        if dialog != "-":
            prefix = binding_key(owner, "Control")
            indices = "".join('+"_"+IntToString(' + slot + ')' for slot in re.findall(r"\[(slot\d+)\]", target))
            dialog = dialog.replace("[i", "[slot")
            guard = f'UMSF48_SelectionOwner("{prefix}"{indices},{target},{dialog})'
            if replay.count(guard) != 1 or replay.index(guard) > replay.index(f"{field}={target};"):
                raise ValueError(f"Missing selection owner guard for {field}")
    return len(claims)
