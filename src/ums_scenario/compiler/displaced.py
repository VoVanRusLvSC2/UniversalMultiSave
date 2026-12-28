"""Preserve visible controls displaced by a later indexed assignment."""
from collections import defaultdict
from functools import cached_property

from ..frontend.recovery_ast import index
from ..presentation import binding_key
from ..source import shape


class Handoffs:
    """Join author proofs to exact getter ranges in executable sections."""

    def __init__(self, source, workers="", includes=None):
        # Expanded can move assignments into generated action workers. Index both
        # sections together so one family cannot silently lose half its writers.
        self.boundary = len(source)
        self.map_script = source
        self.worker_script = workers
        self.edits = {}
        self.counts = {}
        self.histories = {}
        self.art = set()
        self.families = set()
        self.grid_publications = False
        self.rectangle_helpers = []
        self.includes = includes or {}
        self.include_edits = {}

    @cached_property
    def source(self):
        # Large maps without a displaced family never need a second buffer.
        return self.map_script + ("\n" + self.worker_script if self.worker_script else "")

    @cached_property
    def slots(self):
        sites = defaultdict(list)
        if "UMSF48_Handoff" in self.source:
            return sites
        tree = index(self.source)
        if tree["errors"]:
            return sites
        ends = {start: end for start, end, _, name, arity in tree["calls"]
                if name == "DialogControlLastCreated" and not arity}
        for name, axes, start, parent in tree["widgets"]["buttonTransfers"]:
            sites[name].append((axes, start, ends.get(start), parent))
        return sites

    @cached_property
    def art_sites(self):
        sites = defaultdict(list)
        if "UMSF49_ArtHandoff" in self.source:
            return sites
        tree = index(self.source)
        if tree["errors"]:
            return sites
        ends = {start: end for start, end, _, name, arity in tree["calls"]
                if name == "DialogLastCreated" and not arity}
        for name, start in tree["widgets"]["dialogPublications"]:
            if start in ends:
                sites[name].append((start, ends[start]))
        return sites

    def bind_art(self, path):
        # The original recipe must have exactly one executable publication.
        sites = self.art_sites[path]
        if len(sites) != 1 or sites[0][0] in self.edits:
            return False
        start, end = sites[0]
        key = binding_key(path, "Dialog")
        self.edits[start] = end, f'UMSF49_ArtHandoff("{key}",{path},'
        self.art.add(path)
        return True

    def bind_families(self, paths):
        # Record every peer or none. A partial ordering is not replayable.
        if self.art or not paths or "UMSF50_Publish" in self.source:
            return False
        starts = set()
        for path in paths:
            sites = self.art_sites[path]
            if len(sites)!=1 or sites[0][0] in self.edits or sites[0][0] in starts:
                return False
            starts.add(sites[0][0])
        for path in paths:
            start,end = self.art_sites[path][0]
            key = binding_key(path, "Dialog")
            self.edits[start] = end, f'UMSF50_Publish("{key}",{path},'
            self.families.add(path)
        return True

    def bind(self, path, slots, owner):
        """Require a complete match across the executable sections."""
        name = shape(path)
        if not name.endswith("[]") or not name[:-2].isidentifier():
            return False
        sites = self.slots[name]
        if len(sites) != len(slots) or any(not axes or len(axes) != 1 or not axes[0].isidentifier()
                                           or end is None or parent != shape(owner)
                                           for axes, _, end, parent in sites):
            return False
        if sorted(axes for axes, _, _, _ in sites) != sorted(slots):
            return False
        key = binding_key(path, "Control")
        for (cursor,), start, end, _ in sites:
            address = f'"{key}"+"_"+IntToString({cursor})'
            old = f"{name[:-2]}[{cursor}]"
            self.edits[start] = end, f"UMSF48_Handoff({address},{old},"
        self.counts[path] = len(sites)
        return True

    def _render(self, begin, limit):
        parts = []
        last = begin
        for start, (end, prefix) in sorted(self.edits.items()):
            if begin <= start < limit:
                if not last <= start < end <= limit:
                    raise ValueError("Invalid displaced control range")
                parts.extend((self.source[last:start], prefix, self.source[start:end], ")"))
                last = end
        parts.append(self.source[last:limit])
        return "".join(parts)

    def apply(self):
        for path, plan in self.include_edits.items():
            body = plan.apply()
            if self.includes[path] not in (body, plan.map_script):
                raise ValueError(f"Changed include during handoff: {path}")
            self.includes[path] = body
        if not self.edits:
            return self.map_script
        declaration = "int UMSF48_Handoff(string key,int previous,int current);\n"
        if not self.counts:
            declaration = ""
        for name in self.rectangle_helpers:
            declaration += f"region {name}(region area);\n"
        if self.grid_publications:
            declaration += "int UMSF50_GridClaim(string key,string owner,int parent,bool panel,int id);\n"
        if self.families:
            declaration += "int UMSF50_Publish(string key,int previous,int current);\n"
        if self.art:
            declaration += "int UMSF49_ArtHandoff(string key,int previous,int current);\n"
        return declaration + self._render(0, self.boundary)

    def workers(self):
        from .player_history import instrument
        body = self._render(self.boundary + 1, len(self.source)) if self.edits else self.worker_script
        return instrument(body, self.histories)
