"""Bind cinematic callbacks and campaign player entry points."""

import re
import xml.etree.ElementTree as ET

from .source import PATH, block, clean
from .templates import galaxy

CINEMA = galaxy("Cinematics")


def instrument(code):
    """Wrap direct custom calls, leaving library code, comments and quoted paths alone."""
    pattern = r"\bCutscene(CreateNoPosition|CreateNew|Create|Pause|Play|PlayCutsceneRangeOverTime|SetTime|Stop|Show|SetGlobalFilter|SetFilter|RemoveFilter|GoToBookmark)(?=\s*\()"
    for m in reversed(list(re.finditer(pattern, clean(code)))):
        code = code[: m.start()] + "UMS_Film" + m[1] + code[m.end() :]
    return code


def pin_fields(root, code):
    """Keep anonymous editor record members stable across save and reopen."""
    structs = re.findall(r"^struct\s+(gs_\w+)\s*\{(.*?)^\};", clean(code), re.MULTILINE | re.DOTALL)
    definitions = root.findall("Element[@Type='Structure']")
    variables = {v.get("Id"): v for v in root.findall("Element[@Type='Variable']")}
    if len(structs) != len(definitions):
        return {}
    pinned = {}
    for (_, body), node in zip(structs, definitions):
        names = re.findall(r"^\s*\w+(?:\[\d+\])*\s+lv_(\w+)\s*;", body, re.MULTILINE)
        members = [
            variables[v.get("Id")]
            for v in node.findall("Variable")
            if v.get("Id") in variables and variables[v.get("Id")].find("Disabled") is None
        ]
        if len(names) != len(members):
            continue
        for name, member in zip(names, members):
            if re.fullmatch("[a-z]{16}", name) and member.find("Identifier") is None:
                field = ET.Element("Identifier")
                field.text = name
                member.insert(0, field)
                pinned[member.get("Id")] = name
    return pinned


def local_films(root, code):
    """Use a map-owned player for supported blocking campaign scenes."""
    definitions = {e.get("Id"): e for e in root.findall("Element[@Type='Param']")}
    actions = root.findall("Element[@Type='FunctionCall']")
    candidates = [
        a for a in actions if a.find("FunctionDef[@Library='VoiC'][@Id='8FBBBBAF']") is not None
    ]
    pattern = (
        r'(?m)^([ \t]*)libVoiC_gf_CampaignPlayCutscene2\(("[^"\n]+"|'
        + PATH
        + r"),\s*true,\s*true\);"
    )
    calls = list(re.finditer(pattern, code))
    if not candidates or len(candidates) != len(calls):
        return code, 0
    updates = []
    for action in candidates:
        param = definitions.get(action.find("Parameter").get("Id"))
        if param is None:
            continue
        path = param.findtext("Value")
        if path:
            literal = '"' + path.replace("\\", "\\\\") + '"'
            choices = [m for m in calls if m[2] == literal]
        else:
            choices = [m for m in calls if m[2].startswith("gv_")]
        if len(choices) != 1:
            continue
        match = choices[0]
        statement = "UMS_FilmCampaign(" + match[2] + ");"
        # Preserve the enclosing GUI branch when replacing a nested movie action.
        branch = action.find("SubFunctionType")
        for child in list(action):
            action.remove(child)
        ET.SubElement(action, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
        if branch is not None:
            action.append(branch)
        ET.SubElement(action, "ScriptCode").text = block(statement)
        updates.append((match.start(), match.end(), match[1] + statement))
    for start, end, statement in sorted(updates, reverse=True):
        code = code[:start] + statement + code[end:]
    return code, len(updates)


LOCAL_FILM = galaxy("CampaignFilms")


def film_source(campaign):
    """Emit the full-screen player only when the map uses a campaign movie action."""
    if not campaign:
        return CINEMA
    return (
        CINEMA.replace("// UMS_CAMPAIGN_PLAYER", LOCAL_FILM)
        .replace("// UMS_REOPEN_OVERLAY", "else { id=UMS_FilmOverlay(path,viewers); }")
        .replace(
            "// UMS_WATCH_OVERLAY",
            "if (ufId[16]!=c_cutsceneNone) { DialogSetVisible(uwFilmDialog,ufAudience[16],true); TriggerExecute(uwWatch,true,false); }",
        )
    )
