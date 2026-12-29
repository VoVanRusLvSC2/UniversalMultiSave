"""Compile native recursive entry plans with the map's worker bindings."""


class RecursiveEntries:
    """Commit newly allocated owners only after all child workers compile."""

    def __init__(self, floor, source, cinema, compile_worker):
        self.floor = floor
        self.source = source
        self.cinema = cinema
        self.compile = compile_worker
        self.entries = {}

    def expand(self, body, helpers):
        return self._expand(body, helpers, False)

    def _expand(self, body, helpers, partition):
        owners = {name: item[0] for name, item in self.entries.items()}
        flat, sites, staged = self.compile(
            "", body, self.floor, self.source, self.cinema,
            children=(helpers, owners, partition),
        )
        self.entries.update(staged)
        return flat, sites
