"""Audit scalar XML panel snapshots in the emitted and packed Galaxy code."""
from collections import Counter
import re

from ..presentation import binding_key
from ..templates import galaxy


def plans(rows):
    entries = {}
    claims = Counter(line.split("\t")[2] for line in rows
                     if line.startswith("Supported\tControl\t") and "\tAuthored panel " in line)
    for row in rows:
        if not row.startswith("PanelSurface50\t"):
            continue
        _, role, field, layout, mode, owner, visible, fades = row.split("\t")
        positioned = f"StockPosition\tControl\t{field}"
        hookup = f"LayoutBinding\tc_triggerControlTypePanel\t{field}\t {layout}"
        if (role != "Control" or field in entries or mode not in ("-1","0","1") or
                not re.fullmatch(r"\w+(?:\.\w+)?", field) or
                not re.fullmatch(r'"[\w/.$:@ -]+"',layout) or not re.fullmatch(r"\w+",owner)
                or int(visible)<1 or (int(fades)<1 if mode=="-1" else int(fades)!=0)
                or rows.count(positioned) != int(mode=="-1") or rows.count(hookup)!=1):
            raise ValueError(f"Unverified panel surface for {field}")
        entries[field] = layout, mode
    if claims != Counter(entries.keys()):
        raise ValueError("Missing or repeated panel surface claim")
    return entries


def verify(entries, words, bodies, require):
    require(galaxy("PanelSurface50"), "UMSF50_PanelSurface", journal=True)
    require(galaxy("GraphControl49"), "UMSF49_FadeMatches", journal=True)
    lo, hi = bodies["UMSX_Prepare"]
    drained = words.index("UMSX_EndLayout", lo, hi)
    for field, (layout, mode) in entries.items():
        key = binding_key(field,"Control")
        call = f'UMSF50_PanelSurface("{key}",{field},{layout},{mode},'
        geometry = f'if ({field}>0) {{ UMSX_StockPosition47({field}); }}' if mode=="-1" else ""
        require(f'k="{key}"; if (!{call}0)) {{ return; }} UMS_SaveBool(k+"Live",{field}>0);'
                f'{geometry} if ({field}>0) {{ UMSX_Control(k,{field},true); }}',
                "UMSF50_PanelSurface", bodies["UMS_AutoSave"])
        require(f'if (!{call}1)) {{ return false; }}', "UMSF50_PanelSurface", bodies["UMS_AutoCheckFields"])
        require(f'if (!{call}2)) {{ return false; }}', "UMSF50_PanelSurface", (drained,hi))
        stamp=f'"UMS.xml."+IntToString({field})'
        require(f'k="{key}"; if (UMS_LoadBool(k+"Live")) {{ '
                f'if ({field}<=0 || !DataTableValueExists(true,{stamp}) || '
                f'DataTableGetString(true,{stamp})!={layout}) {{ '
                f'{field}=UMSX_DialogControlHookupStandard(c_triggerControlTypePanel,{layout}); }} '
                f'if ({field}<=0) {{ DataTableSetString(true,"UMS.VerifyError","Layout binding missing "+k); }} '
                f'else {{ if ({field}>0) {{ UMSX_Control(k,{field},false); }} }} }} '
                f'else {{ {field}=c_invalidDialogControlId; }}', "UMSX_DialogControlHookupStandard",
                bodies["UMS_AutoPrepareFields"], journal=True)


def verify_writers(stream, ends, rows):
    """The generated adapter alone cannot show whether setters were intercepted."""
    from ..parser.lexer import tokens
    claims = [line.split("\t") for line in rows if line.startswith("PanelSurface50\t")]
    if not claims:
        return 0
    words = [token.text for token in stream]
    wrapped = {"UMSX_Fade": "fade", "UMSX_DialogControlSetVisible": "visibility"}
    direct = {"DialogControlFadeTransparency", "DialogControlSetVisible"}
    hooks = Counter()
    sites = Counter()
    fields = {tuple(t.text for t in tokens(row[2])):row[2] for row in claims}
    roots = {key[0] for key in fields}
    paths = {row[3]:row[2] for row in claims}
    for i, word in enumerate(words):
        if word in wrapped or word in direct:
            if words[i+1:i+2]!=["("] or words[i+2] not in roots:
                continue
            j=i+3
            while words[j]==".":
                j+=2
            field=fields.get(tuple(words[i+2:j]))
            if field and words[j]==",":
                if word in direct:
                    raise ValueError(f"Untracked XML writer for {field}")
                sites[field,wrapped[word]]+=1
        if word!="UMSX_DialogControlHookupStandard" or words[i+1:i+4]!=["(","c_triggerControlTypePanel",","]:
            continue
        path = words[i+4]
        if path not in paths:
            continue
        field = paths[path]
        key = [t.text for t in tokens(field)]
        if words[i-1]=="=":
            if words[i-1-len(key):i-1]==key:
                hooks[field,"direct"]+=1
            continue
        start = ends[i+1]+2
        expected = key+["=","DialogControlLastCreated","(",")",";"]
        if words[start:start+len(expected)]!=expected:
            continue
        start += len(expected)
        for setter in ("UMSX_Fade","UMSX_DialogControlSetVisible","UMSX_DialogControlSetPosition"):
            head = [setter,"(","DialogControlLastCreated","(",")",",","PlayerGroupAll","(",")",","]
            if words[start:start+len(head)]!=head or words[ends[start+1]+1]!=";":
                raise ValueError(f"Incomplete initial panel journal for {field}")
            start=ends[start+1]+2
        hooks[field,"cursor"]+=1

    for _, _, field, _, mode, _, visible, fades in claims:
        seeded = int(mode=="-1")
        # A restore always contains a direct rehook. Only a scripted startup
        # can supply an additional direct hookup or the seeded cursor.
        if (hooks[field,"direct"]!=2-seeded or hooks[field,"cursor"]!=seeded
                or sites[field,"visibility"]+seeded<int(visible)
                or sites[field,"fade"]+seeded<int(fades)):
            raise ValueError(f"Incomplete packed panel writers for {field}")
    return len(claims)
