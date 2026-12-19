"""SC2 requires literal preload parameters at compile time, before the lobby is known."""
import xml.etree.ElementTree as ET

BANK_NAMES = ('UniversalMultiSave','UniversalMultiSaveB')
# NativeLib.BankPreload accepts 0..15. Player 0 is neutral, 16 is c_playerAny.
PLAYER_SLOTS = range(1,16)

def register_banks(root):
    """Update only UMS registrations, preserving other campaign banks."""
    for entry in list(root.findall("Bank")):
        if entry.get("Name") in BANK_NAMES:
            root.remove(entry)
    for slot in PLAYER_SLOTS:
        for name in BANK_NAMES:
            ET.SubElement(root,"Bank",Name=name,Player=str(slot))

