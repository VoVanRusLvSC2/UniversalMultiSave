"""Reuse immutable Recovery query results, never a mutable JS syntax tree."""
from collections import Counter, OrderedDict
from functools import lru_cache
from hashlib import sha256
from pathlib import Path
import os
import sys
import threading
import time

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
    import _quickjs
    from ..native import core
    # Invalidate across engine changes, including a locally rebuilt extension.
    try:
        # Either engine can change the input or interpretation of a cached query.
        digest = sha256()
        for module in (_quickjs, core):
            digest.update(bytes.fromhex(core.digest(Path(module.__file__))))
        return digest.digest()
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


_stack_guard = threading.Lock()


def _query_seconds(full, name, args):
    """Bound large, whole-tree passes separately from small lookups.

    On Windows the QuickJS deadline includes time spent descheduled
    behind parallel builds. Scale with the source, never with retries.
    """
    base = 90 if full else 35
    if name not in ("umsTree", "umsProject") or not args or not isinstance(args[0], str):
        return base
    mib = (len(args[0]) + (1 << 20) - 1) >> 20
    return max(base, min(180, 35 * mib))


def _deep_query(bundle, memory, full, name, args):
    """Retry a pure export on a larger native stack, never a modified context."""
    from concurrent.futures import Future
    result = Future()

    def run():
        try:
            vm = RecoveryQueries(bundle, full)
            vm.memory = memory
            vm.stack = 4 * 1024 * 1024
            result.set_result(vm._invoke(name, args))
        except BaseException as exc:
            result.set_exception(exc)

    # Changing the JS ceiling on the original Windows thread can exhaust
    # its native stack. Reserve a separate stack and restore the default
    # immediately after launch, before waiting for the result.
    with _stack_guard:
        prior = threading.stack_size()
        try:
            threading.stack_size(max(prior, 8 * 1024 * 1024))
            thread = threading.Thread(target=run, name="ums-deep-ast")
            thread.start()
        finally:
            threading.stack_size(prior)
    thread.join()
    return result.result()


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
            import quickjs
            vm = quickjs.Context()
            vm.set_memory_limit(self.memory)
            vm.set_max_stack_size(self.stack)
            vm.set_time_limit(90 if self.full else 35)
            vm.eval(self.bundle)
            self.context = vm
        return self.context

    def eval(self, code):
        # Developer probes may alter JS globals. Never share results from
        # an instrumented context with the compiler or with another probe.
        self.modified = True
        return self._context().eval(code)

    def _invoke(self, name, args):
        context = self._context()
        context.set_time_limit(_query_seconds(self.full, name, args))
        return context.get(name)(*args)

    def _pure(self, name, args):
        import quickjs
        try:
            return self._invoke(name, args)
        except quickjs.StackOverflow:
            self.context = None
            return _deep_query(self.bundle, self.memory, self.full, name, args)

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
