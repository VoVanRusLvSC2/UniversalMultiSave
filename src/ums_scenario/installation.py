"""Construct an editable entry point before the map-specific compiler runs."""

import hashlib
import re
import xml.etree.ElementTree as ET

from . import source as bind
from .analysis.call_graph import functions, suspending
from .parser.lexer import tokens

LIB = "A55E0401"
E = ET.SubElement


def default_id(path):
    """Keep the same bank ID when the map is moved between computers."""
    name = path.stem
    slug = re.sub("[^A-Za-z0-9_]", "_", name).strip("_")
    if name == slug and len(slug) <= 48:
        return slug
    return (slug[:32] or "Map") + "_" + hashlib.sha256(name.encode()).hexdigest()[:10]


def expose_script(folder):
    """Preserve a script-only map in an include called from the editor's InitCustomScript."""
    script = folder / "MapScript.galaxy"
    text = bind.read(script)
    mask = bind.clean(text)
    if LIB in text or "gt_UMSStart" in mask:
        raise ValueError("Choose the original script map without UMS.")
    initializers = [fn for fn in functions(text) if fn.name == "InitMap"]
    if (
        len(initializers) != 1
        or initializers[0].kind != "void"
        or bind.clean(initializers[0].arguments).strip()
    ):
        raise ValueError("A script-only map needs one void InitMap() entry.")
    if "InitMap" in suspending(list(functions(text))):
        raise ValueError(
            "The script initializer can suspend. Move delayed actions to a map event."
        )
    reserved = {"InitCustomScript","InitTriggers","InitLibs","InitGlobals","InitVariables","InitBanks"}
    names = {t.text for t in tokens(text)}
    renames = {"InitMap": "umsSourceInit"}
    for symbol in sorted(reserved & names):
        definitions = [fn for fn in functions(text) if fn.name == symbol]
        if (len(definitions)!=1 or definitions[0].kind!="void"
                or definitions[0].arguments.strip() or '"'+symbol+'"' in names):
            raise ValueError(f"Ambiguous editor initializer {symbol}")
        renames[symbol] = "umsSource" + symbol
    if names.intersection(renames.values()):
        raise ValueError("A script symbol collides with editor initialization.")
    init = initializers[0]
    calls = list(re.finditer(r"\blibNtve_InitLib\s*\(\s*\)\s*;", mask))
    edits = []
    if calls:
        if "InitLibs" in renames and re.match(r"\s*InitLibs\s*\(\s*\)\s*;", mask[init.body_start:init.body_end]):
            init = next(fn for fn in functions(text) if fn.name == "InitLibs")
        if (
            len(calls) != 1
            or not init.body_start <= calls[0].start() < init.body_end
            or mask[init.body_start : calls[0].start()].strip()
        ):
            raise ValueError(
                "NativeLib initialization must be the first statement in InitMap."
            )
        edits.append((calls[0].start(), calls[0].end(), ""))
    for m in re.finditer(
        r'(?im)^[ \t]*include[ \t]+"TriggerLibs[\\/]NativeLib(?:\.galaxy)?"', text
    ):
        if "include" in mask[m.start() : m.end()].lower():
            edits.append((m.start(), m.end(), ""))
    for token in tokens(text):
        if token.text in renames:
            edits.append((token.start, token.end, renames[token.text]))
    for a, b, fragment in sorted(edits, reverse=True):
        text = text[:a] + fragment + text[b:]
    local = folder / "Base.SC2Data/UMSMapSource.galaxy"
    if local.exists() or (folder / local.name).exists():
        raise ValueError("UMSMapSource.galaxy already exists in this map.")
    local.parent.mkdir(exist_ok=True)
    local.write_text(text, "utf8")
    include = 'include "UMSMapSource"'
    root = ET.fromstring(
        '<TriggerData><Root><Item Type="CustomScript" Id="AB260010"/></Root></TriggerData>'
    )
    item = E(root, "Element", Type="CustomScript", Id="AB260010")
    E(item, "ScriptCode").text = bind.block(include)
    E(item, "InitFunc").text = "umsSourceInit"
    ET.ElementTree(root).write(
        folder / "Triggers", encoding="utf-8", xml_declaration=True
    )
    # The editor requires the version descriptor even when the XML parses.
    # This is the descriptor emitted for both the bundled mod and the demo.
    version = folder / "Triggers.version"
    if not version.exists():
        version.write_bytes(
            bytes.fromhex(
                "636465736769727402000000b9810100050000000000000011000000b9810100000000003fe7056b01000000"
            )
        )
    components = folder / "ComponentList.SC2Components"
    tree = ET.parse(components)
    if tree.find("DataComponent[@Type='trig']") is None:
        E(tree.getroot(), "DataComponent", Type="trig").text = "Triggers"
        tree.write(components, encoding="utf-8", xml_declaration=True)
    script.write_text(
        'include "TriggerLibs/NativeLib"\n'
        + include
        + "\nvoid InitMap () {\n    libNtve_InitLib();\n    umsSourceInit();\n}\n",
        "utf8",
    )


def link_mod(folder):
    """Attach the installed mod only for standalone Expanded CLI output."""
    xml = folder / "DocumentInfo"
    tree = ET.parse(xml)
    deps = tree.find("Dependencies")
    if deps is None:
        deps = E(tree.getroot(), "Dependencies")
    E(deps, "Value").text = "file:Mods/UniversalMultiSave.SC2Mod"
    tree.write(xml, encoding="utf-8", xml_declaration=True)
    script = folder / "MapScript.galaxy"
    script.write_text(
        bind.read(script).replace(
            'include "UMSMapSource"', 'include "LibA55E0401"\ninclude "UMSMapSource"', 1
        ),
        "utf8",
    )


def add_start(folder, map_id, title, *, in_memory=False):
    """Add one GUI map-init action plus matching Galaxy for the adapter to analyze."""
    xml, script = folder / "Triggers", folder / "MapScript.galaxy"
    if not all(
        (folder / f).is_file()
        for f in (
            "MapScript.galaxy",
            "MapInfo",
            "DocumentInfo",
            "ComponentList.SC2Components",
        )
    ):
        raise ValueError("Save the map with editable triggers in the SC2 Editor first.")
    def load_tree():
        parser = ET.XMLParser(target=ET.TreeBuilder(insert_comments=True))
        return ET.parse(xml, parser=parser).getroot()

    root = load_tree() if xml.exists() else None
    # Match the comment-free parser's empty document test. Text following
    # a comment is stored on the comment node itself by this parser.
    if root is None or (
        root.tag == "TriggerData" and not root.attrib and not (root.text or "").strip()
        and all(child.tag is ET.Comment and not (child.tail or "").strip() for child in root)
    ):
        expose_script(folder)
        root = load_tree()
    code = bind.read(script)
    if (
        LIB in code
        or LIB in bind.read(xml)
        or "universalmultisave.sc2mod" in bind.read(folder / "DocumentInfo").lower()
        or "gt_UMSStart" in code
    ):
        raise ValueError("UMS is already present. Choose the original map without UMS.")
    if not re.search(r"(?m)^\s*void\s+InitMap\s*\(\s*\)\s*\{", bind.clean(code)):
        raise ValueError("The map has no editor InitMap function.")
    ids = [f"AB2600{i:02X}" for i in range(6)]
    if {n.get("Id") for n in root.findall("Element")} & set(ids):
        raise ValueError("A trigger ID conflicts with the installer.")
    tree = root.find("Root")
    if tree is None:
        raise ValueError("Missing GUI root. Export the editable map.")
    E(tree, "Item", Type="Trigger", Id=ids[0])
    trigger = E(root, "Element", Type="Trigger", Id=ids[0])
    E(trigger, "Identifier").text = "UMSStart"
    E(trigger, "Label", Type="Label", Library="Ntve", Id="00000011")
    E(trigger, "Event", Type="FunctionCall", Id=ids[1])
    E(trigger, "Action", Type="FunctionCall", Id=ids[2])
    event = E(root, "Element", Type="FunctionCall", Id=ids[1])
    E(event, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000120")
    load = E(root, "Element", Type="FunctionCall", Id=ids[2])
    E(load, "FunctionDef", Type="FunctionDef", Library=LIB, Id="40E86460")
    for uid, (pid, value, t) in zip(
        ids[3:],
        [
            ("A6BF8277", map_id, "string"),
            ("960617C6", title, "string"),
            ("79B8D09E", "1", "int"),
        ],
    ):
        E(load, "Parameter", Type="Param", Id=uid)
        arg = E(root, "Element", Type="Param", Id=uid)
        E(arg, "ParameterDef", Type="ParamDef", Library=LIB, Id=pid)
        E(arg, "Value").text = value
        E(arg, "ValueType", Type=t)
    if not in_memory:
        ET.ElementTree(root).write(xml, encoding="utf-8", xml_declaration=True)
    # Append the trigger in the same order as the GUI tree. Register once.
    from .frontend.recovery_ast import entry_span
    span = entry_span(code)
    if span is None:
        # Keep the existing extended-syntax path for script fragments.
        initializers = [fn for fn in functions(code) if fn.name == "InitMap"]
        if len(initializers) != 1:
            raise ValueError("Expected a single map initializer.")
        init = initializers[0]
        span = init.start, init.body_start, init.body_end
    start, opening, end = span
    if any(t.text == "return" for t in tokens(code[opening:end])):
        raise ValueError(
            "InitMap can return before UMS registration. Use manual setup."
        )
    call = f'    libA55E0401_gf_LoadUMS("{map_id}", "{title}", 1);'
    worker = (
        """trigger gt_UMSStart;
bool gt_UMSStart_Func (bool testConds, bool runActions) {
    // Actions
    if (!runActions) { return true; }
"""
        + call
        + """
    return true;
}

"""
    )
    setup = '    gt_UMSStart=TriggerCreate("gt_UMSStart_Func");\n    TriggerAddEventMapInit(gt_UMSStart);\n'
    code = (
        code[:start]
        + worker
        + code[start:end]
        + "\n    libA55E0401_InitLib();\n"
        + setup
        + code[end:]
    )
    script.write_text(code, "utf-8")
    if in_memory:
        return root


def game_revision(folder):
    """Fingerprint original gameplay files, never the generated UMS or session ID."""
    digest = hashlib.sha256()
    for path in sorted(folder.rglob("*"), key=lambda p:p.as_posix().lower()):
        if not path.is_file():
            continue
        name = path.relative_to(folder).as_posix().lower()
        if name not in ("objects", "mapinfo", "regions") and not name.endswith(".galaxy"):
            continue
        digest.update(name.encode("utf8")+b"\0")
        digest.update(hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()[:24]
