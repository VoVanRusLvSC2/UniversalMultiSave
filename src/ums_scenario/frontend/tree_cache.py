"""Opt-in local Recovery cache for repeated batch builds. No map data in output."""
from contextlib import contextmanager
from contextvars import ContextVar
from hashlib import sha256
import codecs
import json
import os
from pathlib import Path
from ..native import core

_scope = ContextVar("recovery_cache", default=None)


def _inputs(files, settings):
    return json.dumps(settings, sort_keys=True).encode(), [(str(p), text) for p, text in files.items()]


def fingerprint(files, settings, rules, *, root=None, engine=b""):
    return core.cache_fingerprint(engine, *_inputs(files, settings), list(rules), root)


@contextmanager
def project(files, settings, dependencies):
    from .query_cache import _engine
    directory = os.getenv("UMS_AST_CACHE")
    scope = None
    if directory and directory != "off":
        root = Path(__file__).resolve().parents[1]
        engine = _engine()
        if engine and (root / "frontend" / "recovery_ast.py").is_file():
            try:
                key = core.project_fingerprint(engine, *_inputs(files, settings), root, list(dependencies))
                if key:
                    scope = Path(directory) / key
            except (OSError, TypeError, ValueError):
                pass
    token = _scope.set(scope)
    try:
        yield
    finally:
        _scope.reset(token)


def current():
    return _scope.get()


def cached(scope, source, parse):
    if scope is None:
        return parse(source)
    key = sha256(source.encode()).hexdigest()
    return cached_result(scope, key, lambda: parse(source))


def cached_result(scope, key, compute):
    """The Rust store validates envelopes. A malformed record triggers a fresh analysis."""
    payload = core.cache_read(scope, key)
    if payload is not None:
        try:
            if payload.startswith(b"S"):
                return codecs.decode(memoryview(payload)[1:], "utf-8")
            return json.loads(payload)
        except (ValueError, RecursionError):
            pass
    tree = compute()
    try:
        # Keep the existing string marker and legacy JSON format.
        payload = (b"S" + tree.encode() if type(tree) is str else
                   json.dumps(tree, separators=(",", ":")).encode())
        core.cache_write(scope, key, payload)
    except (OSError, RecursionError, TypeError, ValueError):
        pass
    return tree
