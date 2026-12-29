"""Preserve visible controls displaced by a later indexed assignment."""
from functools import cached_property

from ..frontend.recovery_ast import index
from ..native import core


class Handoffs:
    """Join author proofs to exact getter ranges in executable sections."""

    def __init__(self, source, workers="", includes=None):
        # Expanded can move assignments into generated action workers. Index both
        # sections together so one family cannot silently lose half its writers.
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
    def _sites(self):
        return core.PublicationSites(index(self.source))

    def _windows(self, paths, family):
        if "UMSF49_ArtHandoff" in self.source or (family and (self.art or "UMSF50_Publish" in self.source)):
            return False
        paths = list(paths)
        edits = self._sites.windows(paths, family, set(self.edits))
        if not edits:
            return False
        self.edits.update(edits)
        (self.families if family else self.art).update(paths)
        return True

    def bind_art(self, path):
        return self._windows([path], False)

    def bind_families(self, paths):
        return self._windows(paths, True)

    def bind(self, path, slots, owner):
        if "UMSF48_Handoff" in self.source:
            return False
        edits = self._sites.buttons(path, slots, owner, set(self.edits))
        if not edits:
            return False
        self.edits.update(edits)
        self.counts[path] = len(edits)
        return True

    def _render(self):
        if not self.edits:
            return self.map_script, self.worker_script
        flags = (bool(self.counts), self.grid_publications, bool(self.families), bool(self.art))
        return core.render_publications(self.map_script, self.worker_script, self.edits, flags, self.rectangle_helpers)

    def apply(self):
        # A stale include must not leave the earlier includes half-published.
        script, _ = self._render()
        pending = {}
        for path, plan in self.include_edits.items():
            body = plan.apply()
            if self.includes[path] not in (body, plan.map_script):
                raise ValueError(f"Changed include during handoff: {path}")
            pending[path] = body
        self.includes.update(pending)
        return script

    def workers(self):
        from .player_history import instrument
        return instrument(self._render()[1], self.histories)
