"""Bind editor action nodes to the exact cinematic statements selected by Rust."""
import xml.etree.ElementTree as ET

from .native import core
from .source import block

CINEMA = core.film_module(False)
instrument = core.film_instrument


def film_source(campaign):
    return core.film_module(True) if campaign else CINEMA


def local_films(root, code):
    """Match parameter identities before changing either copy of an action."""
    candidates = [
        action for action in root.findall("Element[@Type='FunctionCall']")
        if action.find("FunctionDef[@Library='VoiC'][@Id='8FBBBBAF']") is not None
    ]
    if not candidates:
        return code, 0
    definitions = {e.get("Id"): e for e in root.findall("Element[@Type='Param']")}
    paths = []
    for action in candidates:
        ref = action.find("Parameter")
        param = definitions.get(ref.get("Id")) if ref is not None else None
        paths.append((param.findtext("Value") or "") if param is not None else None)
    export, updates = core.campaign_sites(code, paths)
    for index, statement in updates:
        action = candidates[index]
        branch = action.find("SubFunctionType")
        action[:] = []
        ET.SubElement(action, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
        if branch is not None:
            action.append(branch)
        ET.SubElement(action, "ScriptCode").text = block(statement)
    return export, len(updates)


def dialog_waits(actions):
    return core.film_waits(actions, True)
