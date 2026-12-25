"""Check the shipped trigger tree and generated Galaxy against the SDK."""
import json
import os
from pathlib import Path
import xml.etree.ElementTree as ET

from ums_scenario.analysis.actions import ACTION_IDS, adapter_id
from ums_scenario.frontend.recovery_ast import _signatures
from ums_scenario.parser.lexer import pairs, tokens


def definitions(path):
    tree = ET.parse(path)
    return {element.get("Id"): element for element in tree.findall(".//Element[@Type='FunctionDef']")}


def declarations(script):
    """Only direct scalar definitions implement a NativeLib action adapter."""
    stream = list(tokens(script))
    ends = pairs(stream)
    result = {}
    for i, token in enumerate(stream[:-2]):
        if not token.text.startswith("UMSX_") or stream[i+1].text != "(":
            continue
        close = ends[i+1]
        if stream[close+1].text != "{":
            continue
        assert token.text not in result, token.text
        result[token.text] = [stream[i-1].text, *(stream[j].text for j in range(i+2, close, 3))]
    return result


root = Path(__file__).resolve().parents[1] / "UniversalMultiSave.SC2Mod"
gui = definitions(root / "Triggers")
native = definitions(os.environ["NATIVE"]) if os.getenv("NATIVE") else None
compiled = declarations((root/"Base.SC2Data/LibA55E0401.galaxy").read_text("utf-8-sig"))
sdk = json.loads(_signatures())["core"]
for name, original in ACTION_IDS.items():
    fn = gui[adapter_id(name)]
    target = fn.findtext("Identifier")
    signature = compiled[target]
    assert signature == sdk[name], (name, signature, sdk[name])
    # The editor supplies the trigger implicitly for event registration.
    event = fn.find("FlagEvent") is not None
    if event:
        assert signature[1] == "trigger", name
    params = [p.get("Id") for p in fn.findall("Parameter")]
    assert len(signature) == 1 + len(params) + int(event), name
    if native is not None:
        assert params == [p.get("Id") for p in native[original].findall("Parameter")], name
print("PASS editor references and compiled signatures for", len(ACTION_IDS), "action adapters")
