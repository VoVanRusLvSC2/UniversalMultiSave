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
