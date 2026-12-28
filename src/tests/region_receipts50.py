"""Run the mod's actual region registration observer in QuickJS fixtures."""
import re
from tracked_source import tracked_source


def with_observer(source):
    text = tracked_source()
    start = text.index("void UMSX_TriggerAddEventUnitRegion")
    body = text[start:text.index("\n}",start)+2]
    body = re.sub(r"^void (\w+)\(([^)]*)\)",lambda m:
                  "function "+m[1]+"("+",".join(p.split()[-1] for p in m[2].split(","))+")",body)
    body = body.replace("string name;", "let name;")
    return body+"\n"+source.replace("TriggerAddEventUnitRegion(", "UMSX_TriggerAddEventUnitRegion(")
