"""Reuse immutable Recovery query results, never a mutable JS syntax tree."""
from collections import Counter, OrderedDict
from functools import lru_cache
from hashlib import sha256
from pathlib import Path
import os
import sys
import threading
import time

from ..native import core
from .tree_cache import cached_result

_LIMIT = 32 * 1024 * 1024
_lock = threading.Lock()
_recent = OrderedDict()
_size = 0
_stats = Counter()


def reset():
    global _size
    with _lock:
        _recent.clear()
        _size = 0
        _stats.clear()


def statistics():
    with _lock:
        return dict(_stats, memory_bytes=_size, entries=len(_recent))


@lru_cache(maxsize=1)
def _engine():
    # The extension statically links the VM. Either a Rust rule change or a
    # QuickJS update now invalidates both project and query caches together.
    try:
        return bytes.fromhex(core.digest(Path(core.__file__)))
    except (OSError, TypeError, AttributeError):
        return None


def _key(engine, name, args):
    digest = sha256(engine)
    for value in (name, *args):
        if type(value) not in (str, bool, int, float, type(None)):
            return None
        raw = str(value).encode("utf-8")
        digest.update(type(value).__name__.encode("ascii"))
        digest.update(len(raw).to_bytes(8, "big"))
        digest.update(raw)
    return digest.hexdigest()


def _remember(key, value):
    global _size
    size = sys.getsizeof(value) + 256
    if size > _LIMIT:
        return
    with _lock:
        if key in _recent:
            return
        while _recent and _size + size > _LIMIT:
            _size -= _recent.popitem(last=False)[1][1]
        _recent[key] = (value, size)
        _size += size


class RecoveryQueries:
    """All inputs to the pure Recovery exports are the bundle and positional values.

    Project queries receive the complete ordered include set and SDK. Independent
    single-source queries need no invalidation when only downstream emitters change.
    Python transformations, packaging and packed checks still run on each build.
    """
    def __init__(self, bundle, full):
        self.bundle = bundle
        self.full = full
        self.memory = 384 * 1024 * 1024
        self.stack = 1024 * 1024
        self.context = None
        self.modified = False
        self.digest = sha256(bundle.encode()).digest()

    def set_memory_limit(self, limit):
        self.memory = limit
        if self.context is not None:
            self.context.set_memory_limit(limit)

    def _context(self):
        if self.context is None:
            self.context = core.RecoveryEngine(self.bundle, self.full, self.memory, self.stack)
        return self.context

    def eval(self, code):
        # Developer probes may alter JS globals. Never share their results.
        self.modified = True
        key, value = self._context().probe(code)
        return self.get(key) if key else value

    def _invoke(self, name, args):
        return self._context().invoke(name, args)

    def _pure(self, name, args):
        try:
            return self._invoke(name, args)
        except core.RecoveryStackError:
            self.context = None
            return core.deep_query(self.bundle, self.full, self.memory, name, args)

    def get(self, name):
        return lambda *args: self.query(name, args)

    def query(self, name, args):
        directory = os.getenv("UMS_AST_CACHE")
        if self.modified or not name.startswith("ums"):
            return self._invoke(name, args)
        if directory == "off":
            return self._pure(name, args)
        key = _key(self.digest, name, args)
        if key is None:
            return self._invoke(name, args)
        with _lock:
            if key in _recent:
                _recent.move_to_end(key)
                _stats["memory_hits"] += 1
                return _recent[key][0]

        computed = False

        def compute():
            nonlocal computed
            computed = True
            start = time.perf_counter()
            result = self._pure(name, args)
            with _lock:
                _stats["calls"] += 1
                _stats["seconds."+name] += time.perf_counter()-start
            return result

        # Small worker fragments are cheaper in memory than thousands of
        # tiny files, particularly on Windows with real-time scanning.
        if directory and any(isinstance(v, str) and len(v)>=16384 for v in args) and _engine():
            scope = Path(directory) / "queries-v1" / _engine().hex() / key[:2]
            value = cached_result(scope, key, compute)
            if not computed:
                with _lock:
                    _stats["disk_hits"] += 1
        else:
            value = compute()
        if type(value) in (str, bool, int, float, type(None)):
            _remember(key, value)
        return value
