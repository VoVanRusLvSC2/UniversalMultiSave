"""Compile native recursive entry plans with the map's worker bindings."""

from ..native import core
from .entry import event_catalog


class HelperGraph(dict):
    """One graph per revision of the map and its local libraries."""

    def __init__(self, candidates):
        super().__init__()
        self.blocked, self.contextual, player = core.helper_effects([
            (f.name, [name for name, _ in f.calls], bool(f.waits))
            for f in candidates
        ])
        self.player_helpers = {
            f.name: (f.kind, f.arguments, f.body) for f in candidates if f.name in player
        }


class RecursiveEntries:
    """Commit newly allocated owners only after all child workers compile."""

    def __init__(self, floor, source, cinema, compile_worker):
        self.floor = floor
        self.source = source
        self.cinema = cinema
        self.compile = compile_worker
        self.entries = {}

    def expand(self, body, helpers):
        try:
            return self._expand(body, helpers, False)
        except ValueError as exc:
            if "expanded body exceeds" not in str(exc):
                raise
        return self._expand(body, helpers, True)

    def _expand(self, body, helpers, partition):
        owners = {name: item[0] for name, item in self.entries.items()}
        flat, sites, pending = helpers.index.plan(
            body, self.floor, owners, partition, event_catalog
        )
        if not partition and len(flat) > 40000 and sites:
            try:
                return self._expand(body, helpers, True)
            except ValueError:
                # The unsplit plan still fits the hard expansion budget.
                pass
        staged = {}
        for name, owner, prologue, child in pending:
            worker, n, fields = self.compile(
                f"uwMap[{owner}]", child, owner, self.source, self.cinema
            )
            if len(worker.encode("utf8")) > core.MAX_WORKER_BYTES:
                raise ValueError("recursive worker exceeds 256 KiB")
            staged[name] = (owner, name, prologue + worker, n, fields, "")
        self.entries.update(staged)
        return flat, sites
