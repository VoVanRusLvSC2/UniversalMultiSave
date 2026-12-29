from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch
from ums_scenario.frontend.tree_cache import current, project
from ums_scenario.frontend.recovery_ast import index, _index

source = 'void F(){ /* 🟢 */ Wait(1.0,0); }'
with TemporaryDirectory() as folder, patch.dict("os.environ", UMS_AST_CACHE=folder):
    dep = Path(folder) / "lib.galaxy"
    dep.write_text("void A(){}")
    files = {"entry": source, "include": "int a;"}
    with project(files, {"strict": False}, [dep]):
        base = current()
        assert base
        tree = index(source)
        assert not tree["errors"]
        _index.cache_clear()
        with patch("ums_scenario.frontend.recovery_ast.parse_tree", side_effect=AssertionError):
            assert index(source) == tree
        next(base.glob("*.json")).write_bytes(b"truncated")
        _index.cache_clear()
        assert index(source) == tree
    assert current() is None
    for changes, strict in [({"include":"int b;"}, False), ({}, True)]:
        with project(files | changes, {"strict": strict}, [dep]):
            assert current() != base
    dep.write_text("void B(){}")
    with project(files, {"strict": False}, [dep]):
        assert current() != base
    with project(files, {}, [dep.with_suffix(".missing")]):
        assert current() is None
print("PASS AST cache handles Unicode, corruption, includes, dependency changes and options")

from hashlib import sha256
from ums_scenario.frontend.tree_cache import cached_result, fingerprint

with TemporaryDirectory() as folder:
    root = Path(folder)
    for name in ("left","right"):
        (root/name).mkdir()
        (root/name/"rule.js").write_bytes(b"same")
    def stamp(name, engine=b"engine"):
        return fingerprint(files, {}, [root/name/"rule.js"], root=root/name, engine=engine)
    assert stamp("left")==stamp("right")
    assert stamp("left")!=stamp("right",b"other")
    (root/"right"/"rule.js").write_bytes(b"changed")
    assert stamp("left")!=stamp("right")

    key = "test"
    target = root/"test.json"
    legacy = b'"from old cache"'
    target.write_bytes(sha256(root.name.encode()+key.encode()+legacy).hexdigest().encode()+b"\n"+legacy)
    assert cached_result(root,key,lambda: None)=="from old cache"
    for value in ("", "S", "🟠\nText", '["a","b"]', None, False, 0, ["S"]):
        target.write_bytes(b"broken")
        assert cached_result(root,key,lambda:value)==value
        def fail():
            raise AssertionError("cache miss")
        stored = cached_result(root,key,fail)
        assert type(stored)==type(value) and stored==value
print("PASS portable rule identities, engine invalidation and compact UTF-8 cache records")

# A native parser change invalidates both project and query entries even when
# the SDK, JS engine and map are identical.
from ums_scenario.frontend.query_cache import _engine
from ums_scenario.native import core

with TemporaryDirectory() as folder:
    binary = Path(folder) / "compiler.pyd"
    with patch.object(core, "__file__", str(binary)):
        _engine.cache_clear()
        binary.write_bytes(b"first")
        first = _engine()
        binary.write_bytes(b"second")
        _engine.cache_clear()
        second = _engine()
        assert first and second and first != second
    _engine.cache_clear()
print("PASS native rule changes invalidate Recovery cache scopes")

# Native traversal and explicitly enumerated inputs must identify the same
# project. In particular a dependency directory can hold mixed-case assets.
with TemporaryDirectory() as folder, patch.dict("os.environ", UMS_AST_CACHE=folder):
    from ums_scenario.frontend import tree_cache
    root = Path(tree_cache.__file__).resolve().parents[1]
    library = Path(folder) / "pkg.SC2Mod"
    library.mkdir()
    module = library / "Library.TriggerLib"
    module.write_text("first")
    rules = [p for p in root.rglob("*") if p.suffix in {".js", ".json", ".py"}]
    config = {"strict": False}
    expected = fingerprint(files, config, rules + [module], root=root, engine=_engine())
    with project(files, config, [library]):
        assert current() == Path(folder) / expected
        module.write_text("second")
        with project(files, config, [library]):
            assert current() and current().name != expected
        assert current().name == expected
    assert current() is None
print("PASS native rule traversal, nested dependency change and context isolation")
