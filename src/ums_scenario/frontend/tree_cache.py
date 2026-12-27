"""Opt-in local Recovery cache for repeated batch builds. No map data in output."""
from contextlib import contextmanager
from contextvars import ContextVar
from hashlib import sha256
import codecs
import json
import os
from pathlib import Path
import tempfile

_scope = ContextVar("recovery_cache", default=None)


def fingerprint(files, settings, rules, *, root=None, engine=b""):
    digest = sha256()

    def add(data):
        digest.update(len(data).to_bytes(8, "big"))
        digest.update(data)

    add(b"recovery-index-v2")
    add(engine)
    add(json.dumps(settings, sort_keys=True).encode())
    # Include order can change name resolution.
    for path, text in files.items():
        add(str(path).encode())
        add(text.encode())
    def identity(path):
        # A temporary QA snapshot changes the checkout prefix, not its
        # analysis rules. Preserve external dependency paths verbatim.
        if root is not None and path.is_relative_to(root):
            return "rule/" + path.relative_to(root).as_posix()
        return "external/" + path.as_posix()

    for path in sorted(rules, key=identity):
        add(identity(path).encode())
        add(path.read_bytes())
    return digest.hexdigest()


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


def _checksum(scope, key, payload):
    digest = sha256(scope.name.encode() + key.encode())
    digest.update(payload)
    return digest.hexdigest().encode()


def cached_result(scope, key, compute):
    """Use a digest-bound JSON envelope, never executable cache entries."""
    target = scope / (key + ".json")
    try:
        raw = target.read_bytes()
        payload = memoryview(raw)[65:]
        if raw[64:65] == b"\n" and raw[:64] == _checksum(scope, key, payload):
            if raw[65:66] == b"S":
                return codecs.decode(payload[1:], "utf-8")
            return json.loads(codecs.decode(payload, "utf-8"))
    except (OSError, ValueError, RecursionError):
        pass
    tree = compute()
    temp = None
    try:
        # Query strings already contain JSON or serialized XML. A type
        # marker avoids quoting and decoding the entire document twice.
        # Legacy JSON envelopes remain readable.
        payload = (b"S" + tree.encode() if type(tree) is str else
                   json.dumps(tree, separators=(",", ":")).encode())
        checksum = _checksum(scope, key, payload)
        scope.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile(dir=scope, delete=False) as stream:
            temp = Path(stream.name)
            stream.write(checksum + b"\n")
            stream.write(payload)
        temp.replace(target)
    except (OSError, RecursionError, TypeError):
        if temp:
            try:
                temp.unlink(missing_ok=True)
            except OSError:
                pass
    return tree
