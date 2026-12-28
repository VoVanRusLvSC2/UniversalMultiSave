"""Audit shape construction, observed registrations and phase ownership."""
from collections import defaultdict

from ..compiler.local_listeners import render as local_template
from ..compiler.region_observers import record
from ..compiler.union_listeners import render as union_template
from ..parser.lexer import tokens
from ..presentation import binding_key, index_table_names
from .archive_scripts import component_tokens

HOOK = "UMSX_TriggerAddEventUnitRegion"


class ListenerSites:
    """Index candidate starts once. Never match comments or identifier suffixes."""

    def __init__(self, sources):
        self.positions = defaultdict(list)
        for source in sources:
            if not any(marker in source for marker in ("UMSL50_IO", "UMSU50_IO", HOOK, "RegionAddRegion")):
                continue
            stream = component_tokens(sources, source)
            for i, token in enumerate(stream):
                name = token.text
                if name == "bool" and i + 1 < len(stream):
                    name = stream[i + 1].text
                if name in (HOOK, "RegionAddRegion") or name.startswith(("UMSL50_IO", "UMSU50_IO")):
                    self.positions[token.text].append((stream, i))

    def count(self, snippet):
        pattern = tuple(t.text for t in tokens(snippet))
        return sum(tuple(t.text for t in stream[i:i + len(pattern)]) == pattern
                   for stream, i in self.positions[pattern[0]])

    def replay(self, source, helper, owner):
        expected = index_table_names(source).replace("TriggerDestroy(", "UMSX_TriggerDestroy(")
        expected = expected.replace("TriggerAddEventUnitRegion(", HOOK + "(")
        if self.count(expected) != 1:
            raise ValueError("Invalid region listener replay " + owner)
        for phase in range(4):
            if self.count(f"{helper}({phase})") != 1:
                raise ValueError(f"Missing or repeated listener phase {phase} for {owner}")


def verify(sources, rows):
    entries = [r.split("\t") for r in rows if r.startswith(("UnionListener50\t", "LocalListener50\t"))]
    if not entries:
        return 0
    sites = ListenerSites(sources)
    owners = set()
    for kind, field, handler, callback, *args in entries:
        if field in owners or handler in owners or field == handler:
            raise ValueError("Conflicting region listener ownership " + handler)
        owners.update((field, handler))
        if kind == "UnionListener50":
            direction, base, part = args
            area = field
            helper = "UMSU50_IO" + binding_key(field, "region")
            body = union_template(field, (handler, callback, direction, base, part))
        else:
            area, direction = args
            helper = "UMSL50_IO" + binding_key(field, "bool")
            body = local_template(field, (handler, callback, area, direction))

        hook = f"{HOOK}({handler},null,{area},{direction});"
        if direction not in ("true", "false") or sites.count(hook) != 1:
            raise ValueError("Invalid foreground region listener " + handler)
        if kind == "UnionListener50":
            if sum(r.startswith(f"Supported\tregion\t{area}\tOwned union.") for r in rows) != 1:
                raise ValueError("Missing union geometry proof " + area)
            # The vision pass may already have wrapped the literal operand.
            wrapped = part.replace("RegionRect(", "UMSR47_RegionRect(").replace("RegionCircle(", "UMSR47_RegionCircle(")
            stamp = record(area, handler)
            if sum(sites.count(f"RegionAddRegion({area},{shape});" + hook + stamp)
                   for shape in {part, wrapped}) != 1:
                raise ValueError("Missing or repeated foreground region union " + area)
        elif sites.count(hook + field + "=false;") != 1:
            raise ValueError("Incorrect foreground rectangle listener " + handler)
        sites.replay(body, helper, field)
    return len(entries)
