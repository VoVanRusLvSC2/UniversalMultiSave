"""Adapt SDK queries to the native Recovery session and local cache."""
from functools import lru_cache
import os
from pathlib import Path
from ..native import core

reset = core.reset_queries
statistics = core.query_stats


@lru_cache(maxsize=1)
def _engine():
    try:
        return bytes.fromhex(core.digest(Path(core.__file__)))
    except (OSError, TypeError, AttributeError):
        return None


class RecoveryQueries:
    """A session is private to one rule bundle, including developer probes."""

    def __init__(self, bundle, full):
        self.bundle = bundle
        self._session = core.RecoverySession(bundle, full)

    @property
    def context(self):
        return self._session if self._session.active() else None

    def set_memory_limit(self, limit):
        self._session.set_memory_limit(limit)

    def set_stack_limit(self, limit):
        self._session.set_stack_limit(limit)

    def eval(self, code):
        key, value = self._session.probe(code)
        return self.get(key) if key else value

    def get(self, name):
        return lambda *args: self.query(name, args)

    @staticmethod
    def _policy():
        directory = os.getenv("UMS_AST_CACHE")
        path = None
        if directory and directory != "off" and _engine():
            path = Path(directory) / "queries-v2" / _engine().hex()
        return directory == "off", path

    def query(self, name, args):
        return self._session.query(name, args, *self._policy())

    def tree(self, source):
        return self._session.tree(source, *self._policy())

    def project(self, files, signatures):
        return self._session.project(files, signatures, *self._policy())
