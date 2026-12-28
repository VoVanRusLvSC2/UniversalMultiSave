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
    profiles = {r.split("\t")[2] for r in rows if r.startswith("GraphControl49\tControl\t")}
    split = {(r[2],r[3]) for r in (line.split("\t") for line in rows)
             if r[0] in {"SplitChild48","ProjectedChild48"}}
    builders = {(r[2],r[3]) for r in (line.split("\t") for line in rows)
                if r[0]=="BuilderControl49" and r[5]=="Raw48" and raw.get(r[2])==r[4]}
    certified = {row.split("\t")[2] for row in rows if row.startswith("Supported\tControl\t")}
    for row in rows:
        if row.startswith("SelectionUse50\t"):
            _, _, field, owner, dialog = row.split("\t")
            key = '"' + binding_key(field,"Control") + '"'
            if (claims.get(key)!=(field,owner,dialog) or owner not in raw or owner not in certified
                    or (owner not in profiles and (owner,dialog) not in (split & builders))
                    or dialog=="-"):
                raise ValueError(f"Unverified selection effects for {field}")
    for row in rows:
        if row.startswith("Supported\tDialog\t") and "\tPage reference into " in row:
            if row.split("\t")[2] not in pages:
                raise ValueError("Missing selected page binding")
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
    expected = {row.split("\t")[2] for row in rows if row.startswith("SelectionUse50\t")} & certified
    # A packed helper cannot quietly disappear by dropping its report row.
    uses = {}
    for row in rows:
        if not row.startswith("PageUses50\t"):
            continue
        _, field, owner, actions = row.split("\t")
        key = binding_key(field, "Dialog")
        allowed = {"DialogSetVisible", "DialogIsVisible", "DialogSetPositionRelative"}
        if (field in uses or field not in pages or claims['"'+key+'"'][1]!=owner
                or (actions!="-" and not set(actions.split(",")) <= allowed)):
            raise ValueError("Invalid page usage proof " + field)
        uses[field] = owner
    for field in pages:
        key = binding_key(field, "Dialog")
        supported = any(r.startswith(f"Supported\tDialog\t{field}\t") for r in rows)
        if supported and field not in uses:
            raise ValueError("Missing page usage proof " + field)
        if "UMSF50_Selection" + key in words or supported:
            expected.add(field)
    for row in rows:
        if not row.startswith("SelectionReadback50\t"):
            continue
        from .window_art import _fingerprint
        _, role, field, owner, digest = row.split("\t")
        if role != ("Dialog" if field in pages else "Control"):
            raise ValueError("Wrong selection readback type " + field)
        key = binding_key(field, role)
        name = "UMSF50_Selection" + key
        sites = [i for i,w in enumerate(words) if w==name]
        if (field not in expected or claims.get('"'+key+'"', ("",""))[1]!=owner or len(sites)!=2):
            raise ValueError("Invalid selection readback "+field)
        expected.remove(field)
        first,last = sites
        if (words[first-1]!="bool" or words[first+1:first+4]!=["(",")","{"] or
                _fingerprint(words[first-1:ends[first+3]+1])!=digest):
            raise ValueError("Modified selection readback "+field)
        start = next((i for i,w in enumerate(words) if w=="UMSX_Prepare" and words[i-1]=="bool"),None)
        if start is None or not start<last<ends[ends[start+1]+1] or "UMSX_EndLayout" not in words[start:last] or (
                words[last-3:last]!=["if","(","!"] or words[last+1:last+5]!=["(",")",")","{"] or
                words[ends[last+4]-3:ends[last+4]]!=["return","false",";"]):
            raise ValueError("Selection readback must follow layout "+field)
    if expected:
        raise ValueError("Missing selection readback "+str(sorted(expected)))
    return len(claims)
