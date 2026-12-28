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


def fingerprint(files, settings, rules, *, root=None, engine=b""):
    def identity(path):
        # A temporary QA snapshot changes the checkout prefix, not its
        # analysis rules. Preserve external dependency paths verbatim.
        if root is not None and path.is_relative_to(root):
            return "rule/" + path.relative_to(root).as_posix()
        return "external/" + path.as_posix()

    return core.cache_fingerprint(
        engine, json.dumps(settings, sort_keys=True).encode(),
        [(str(path), text) for path, text in files.items()],
        [(identity(path), path) for path in rules],
    )


@contextmanager
def project(files, settings, dependencies):
    directory = os.getenv("UMS_AST_CACHE")
    scope = None
    if directory and directory != "off":
        root = Path(__file__).resolve().parents[1]
        rules = [p for p in root.rglob("*") if p.suffix in {".js", ".json", ".py"}]
        for path in map(Path, dependencies):
            if path.is_file():
                rules.append(path)
            elif path.is_dir():
                rules.extend(p for p in path.rglob("*") if p.is_file() and p.suffix.lower() in {".galaxy", ".triggerlib", ".sc2lib", ".sc2mod", ".xml"})
            else:
                break  # Unknown dependencies must not share a persistent entry.
        else:
            try:
                from .query_cache import _engine
                engine = _engine()
                if engine and (root / "frontend" / "recovery_ast.py").is_file():
                    scope = Path(directory) / fingerprint(files, settings, rules, root=root, engine=engine)
            except (OSError, TypeError):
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
