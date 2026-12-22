"""SC2 GameStrings resources. Never localize bank data or simulation decisions."""
from pathlib import Path
import re

rows = Path(__file__).with_name("ui-locales.txt").read_text("utf8").splitlines()
languages = rows[0].split("|")
strings = {lang: {} for lang in languages}
for row in rows[1:]:
    values = row.split("|")
    if len(values) != len(languages) or not all(values) or values[0] in strings["enUS"]:
        raise ValueError(f"Bad localization row {row}")
    for lang, value in zip(languages, values):
        strings[lang][values[0]] = value
strings["esMX"] = strings["esES"].copy()
aliases = {
    "RESTORE REPORT": "Restore report", "Verifying checkpoint": "Checking checkpoint",
    "Checking snapshot": "Checking checkpoint", "Restoring objects": "Objects",
    "Restoring mission data": "Restoring scenario data",
    "Restoring checkpoint fields": "Restoring scenario data",
    "Resuming scenario hooks": "Restoring triggers", "Matching objects": "Verifying restored objects",
    "Matching saved objects": "Verifying restored objects",
}
def key(label):
    label = aliases.get(label, label)
    if label not in strings["enUS"]:
        raise KeyError(label)
    return "UI/UMS42/" + "".join(re.findall("[A-Za-z0-9]+", label))[:60]


def resources(lang):
    lines = {}
    for label, value in strings[lang].items():
        name = key(label)
        if name in lines:
            raise ValueError(name)
        lines[name] = value
        if label in BUTTONS:
            lines[name+"Hot"] = "<c val=\"FFFFFF\">" + value[0] + "</c>" + value[1:]
    return "".join(f"{k}={v}\n" for k,v in lines.items())


BUTTONS = set(re.findall(r'UMSX_ButtonLabel\("([^"]+)"\)',Path(__file__).parent.joinpath("mod","Interface.galaxy").read_text("utf-8-sig")))
BUTTONS -= {"Sort ↑","Sort ↓"}
BUTTONS.add("Sort")


def adapter():
    code = ["text UMSX_UI(string caption) {"]
    for label in [*strings["enUS"], *aliases]:
        code.append(f'    if (caption=="{label}") {{ return StringExternal("{key(label)}"); }}')
    code += ['    return StringToText(caption);','}', 'text UMSX_ButtonLabel(string caption) {']
    for label in sorted(BUTTONS):
        code.append(f'    if (caption=="{label}") {{ return StringExternal("{key(label)}Hot"); }}')
    for arrow in "↑↓":
        code.append(f'    if (caption=="Sort {arrow}") {{ return StringExternal("{key("Sort")}Hot")+StringToText(" {arrow}"); }}')
    return "\n".join(code+['    return UMSX_UI(caption);','}'])
