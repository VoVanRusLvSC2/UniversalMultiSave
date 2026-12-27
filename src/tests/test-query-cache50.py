"""Check query invalidation, bounded memory, corruption and inter-process reuse."""
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch
import os

from ums_scenario.frontend import query_cache as cache
from ums_scenario.frontend.recovery_ast import _vm, analyze_project

large = "// 🟢" + " " * 17000 + "\nvoid X(){Wait(1.0,0);}"
with TemporaryDirectory() as folder, patch.dict(os.environ, UMS_AST_CACHE=folder):
    cache.reset()
    vm = _vm()
    query = vm.get("umsTree")
    expected = query(large, False)
    assert expected and cache.statistics()["calls"] == 1
    assert _vm().get("umsTree")(large, False) == expected
    assert cache.statistics()["memory_hits"] == 1
    cache.reset()
    lazy = _vm()
    assert lazy.get("umsTree")(large, False) == expected
    assert lazy.context is None and cache.statistics()["disk_hits"] == 1
    lazy.eval('umsTree = () => "instrumented"')
    assert lazy.get("umsTree")(large, False) == "instrumented"
    assert query(large, False) == expected
    cache.reset()
    entry, = Path(folder).rglob("*.json")
    entry.write_bytes(b"bad")
    assert query(large, False) == expected and cache.statistics()["calls"] == 1
    assert query(large.replace("Wait","Other"), False) != expected
    assert cache.statistics()["calls"] == 2
    assert query(large, False) == expected
    assert _vm().get("umsWorkerErrors")(large) != expected
    assert cache.statistics()["calls"] == 3
    assert cache._key(b"x","a",("1",)) != cache._key(b"x","a",(1,))
    assert cache._key(b"x","a",("ab","c")) != cache._key(b"x","a",("a","bc"))
    assert cache._key(b"x","a",(False,)) != cache._key(b"x","a",(0,))
    changed = cache.RecoveryQueries(vm.bundle+"\n// changed rules", False)
    assert changed.get("umsTree")(large, False) == expected
    assert cache.statistics()["calls"] == 4
    first = {"entry.galaxy":large,"lib.galaxy":"void F(){}"}
    assert analyze_project(first) != analyze_project(first | {"lib.galaxy":"void G(){}"})
    cache.reset()
    with patch.object(cache, "_LIMIT", 520):
        for i in range(10):
            cache._remember(str(i), str(i))
        assert cache.statistics()["memory_bytes"] <= 520
        assert cache.statistics()["entries"] == 1
    cache.reset()
    with patch.dict(os.environ, UMS_AST_CACHE="off"):
        assert query(large, False) == expected
        assert not cache.statistics()["entries"]
print("PASS Recovery query cache, engine inputs, source, argument types, dependencies, corruption and eviction")
