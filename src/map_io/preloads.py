"""Match the editable GUI startup action to its Galaxy code and emit preloads."""
from dataclasses import dataclass
import re
import xml.etree.ElementTree as ET

from ums_scenario.source import read
from ums_scenario.frontend.calls import statements
from .metadata import PLAYER_SLOTS, bank_names, player_slots


def register_banks(root, map_id, slots=PLAYER_SLOTS):
    """Replace only UMS-owned preloads. Preserve campaign-specific banks."""
    names = bank_names(map_id)
    for entry in list(root.findall("Bank")):
        if entry.get("Name") in (
            *names,
            *("UMS" + n[5:] for n in names),
            "UniversalMultiSave",
            "UniversalMultiSaveB",
        ):
            root.remove(entry)
    for slot in slots:
        for name in names:
            ET.SubElement(root, "Bank", Name=name, Player=str(slot))


def literal_preloads(root, trigger, load, map_id, slots=PLAYER_SLOTS):
    """Create an editable map-owned preload helper so saving in SC2 preserves BankList."""
    names = bank_names(map_id)
    # Maps such as the demo may already preload all slots directly in this trigger.
    nodes = {
        e.get("Id"): e
        for e in root.findall("Element")
        if e.get("Type") in ("Param", "FunctionCall")
    }
    existing = []
    for action in trigger.findall("Action"):
        call = nodes.get(action.get("Id"))
        if (
            call is None
            or call.find("FunctionDef[@Library='Ntve'][@Id='7D278C76']") is None
        ):
            continue
        args = call.findall("Parameter")
        if len(args) != 2 or any(a.get("Id") not in nodes for a in args):
            continue
        name, slot = (nodes[a.get("Id")].findtext("Value") for a in args)
        if name in names and slot and slot.isdigit():
            existing.append((name, int(slot)))
    required = {(name, p) for name in names for p in slots}
    if set(existing) == required and len(existing) == len(required):
        return
    if existing:
        raise ValueError(
            "Remove partial or duplicate map bank preloads before generating the copy."
        )
    helper = "AB220000"
    used = {e.get("Id") for e in root.findall("Element")}
    serial = 0

    def add(kind):
        nonlocal serial
        uid = f"{0xAB220000 + serial:08X}"
        serial += 1
        if uid in used:
            raise ValueError("Preload ID collision. Start from the original map.")
        return ET.SubElement(root, "Element", Type=kind, Id=uid)

    fn = add("FunctionDef")
    ET.SubElement(fn, "Identifier").text = "UMSMapBanks"
    ET.SubElement(fn, "FlagAction")
    root.find("Root").insert(0, ET.Element("Item", Type="FunctionDef", Id=helper))
    for name in names:
        for slot in slots:
            call = add("FunctionCall")
            ET.SubElement(fn, "FunctionCall", Type="FunctionCall", Id=call.get("Id"))
            ET.SubElement(
                call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="7D278C76"
            )
            for key, kind, value in [
                ("437A2BAF", "string", name),
                ("6B3940B7", "int", str(slot)),
            ]:
                arg = add("Param")
                ET.SubElement(call, "Parameter", Type="Param", Id=arg.get("Id"))
                ET.SubElement(
                    arg, "ParameterDef", Type="ParamDef", Library="Ntve", Id=key
                )
                ET.SubElement(arg, "Value").text = value
                ET.SubElement(arg, "ValueType", Type=kind)
    call = add("FunctionCall")
    ET.SubElement(call, "FunctionDef", Type="FunctionDef", Id=helper)
    trigger.insert(
        list(trigger).index(load),
        ET.Element("Action", Type="FunctionCall", Id=call.get("Id")),
    )


@dataclass(frozen=True)
class Startup:
    root: ET.Element
    code: str
    trigger: ET.Element
    action: ET.Element
    map_id: str
    slots: tuple[int, ...]
    review: str


def load_site(code, expected_id=None):
    """Re-resolve the call after every rewrite that may shift source offsets."""
    found = statements(code, "libA55E0401_gf_LoadUMS")
    if len(found) != 1:
        raise ValueError(
            "Expected one direct GUI load_UMS action in a map trigger. Save and export again."
        )
    start, end, map_id = found[0]
    if not map_id or not re.fullmatch(r"[a-zA-Z0-9_]{1,48}", map_id):
        raise ValueError(
            "Set a literal map ID in load_UMS so the editor can preload both files."
        )
    if expected_id is not None and map_id != expected_id:
        raise ValueError("The map ID changed while preparing the script.")
    return start, end, map_id


def prepare_startup(source, players, startup_tree=None):
    """Validate identities before adding UMS actions to the working tree."""
    code = read(source / "MapScript.galaxy")
    # The wizard owns an isolated temporary source. Consume its fresh tree
    # once, then serialize only the final GUI after the binding pass.
    root = startup_tree
    if root is None:
        root = ET.parse(
            source / "Triggers",
            parser=ET.XMLParser(target=ET.TreeBuilder(insert_comments=True)),
        ).getroot()
    ids = [
        e.get("Id")
        for e in root.findall("Element")
        if e.find("FunctionDef[@Library='A55E0401'][@Id='40E86460']") is not None
    ]
    actions = [
        (e, a)
        for e in root.findall("Element[@Type='Trigger']")
        for a in e.findall("Action")
        if a.get("Id") in ids
    ]
    if len(actions) != 1:
        raise ValueError(
            "Expected one direct GUI load_UMS action in a map trigger. Save and export again."
        )
    if any(e.get("Id") in ("AB170000", "AB170001") for e in root.iter()):
        raise ValueError("Adapter already present or ID collision.")
    _, _, map_id = load_site(code)
    trigger, load = actions[0]
    call = root.find(f"Element[@Type='FunctionCall'][@Id='{load.get('Id')}']")
    param = call.find("Parameter") if call is not None else None
    if (
        param is None
        or root.findtext(f"Element[@Type='Param'][@Id='{param.get('Id')}']/Value")
        != map_id
    ):
        raise ValueError(
            "GUI map ID differs from MapScript. Save the original in the editor again."
        )
    slots = player_slots(source, players)
    literal_preloads(root, trigger, load, map_id, slots)
    bank_review = (
        "MapBanks\t"
        + map_id
        + "\t"
        + " ".join(bank_names(map_id))
        + "\nHumanSlots\t"
        + ",".join(map(str, slots))
        + "\tMap bank preloads\n"
    )
    return Startup(root, code, trigger, load, map_id, slots, bank_review)
