"""Check query invalidation, bounded memory, corruption and inter-process reuse."""
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch
import os
import json
import threading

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
    changed = cache.RecoveryQueries(vm.bundle+"\n// changed rules", False)
    assert changed.get("umsTree")(large, False) == expected
    assert cache.statistics()["calls"] == 4
    first = {"entry.galaxy":large,"lib.galaxy":"void F(){}"}
    assert analyze_project(first) != analyze_project(first | {"lib.galaxy":"void G(){}"})
    cache.reset()
    # Exercise the actual native key encoder through observable results.
    echo = cache.RecoveryQueries("function umsEcho(...args){return JSON.stringify(args);}", False)
    query_echo = echo.get("umsEcho")
    assert query_echo("1") != query_echo(1)
    assert query_echo("ab","c") != query_echo("a","bc")
    assert query_echo(False) != query_echo(0)
    assert cache.statistics()["entries"] == 6
    # The Rust cache unit test also checks precise eviction with a 520-byte budget.
    big = cache.RecoveryQueries("function umsLarge(n){return 'x'.repeat(4194304)+n;}", False)
    for i in range(10):
        assert big.get("umsLarge")(i).endswith(str(i))
    assert cache.statistics()["memory_bytes"] <= 32*1024*1024
    assert cache.statistics()["entries"] == 7
    cache.reset()
    with patch.dict(os.environ, UMS_AST_CACHE="off"):
        assert query(large, False) == expected
        assert not cache.statistics()["entries"]
print("PASS Recovery query cache, engine inputs, source, argument types, dependencies, corruption and eviction")

from ums_scenario.frontend.recovery_ast import _validation_vm, _validation_bundle
with TemporaryDirectory() as folder, patch.dict(os.environ, UMS_AST_CACHE=folder):
    cache.reset()
    normal, checks = _vm(), _validation_vm()
    assert "function umsWidgets(" not in checks.bundle
    for name in ("umsWorkerErrors", "umsBindingOrder"):
        for code in (large, large+"void UMSX_Late(){return 1;}",large+"int UMS47_NoEnd("):
            assert checks.get(name)(code)==normal.get(name)(code)
    cache.reset()
    assert _validation_vm().get("umsWorkerErrors")(large)==normal.get("umsWorkerErrors")(large)
    assert cache.statistics()["disk_hits"]==2
    new_rules=cache.RecoveryQueries(_validation_bundle()+"\n// changed validator", False)
    assert new_rules.get("umsWorkerErrors")(large)==checks.get("umsWorkerErrors")(large)
    assert cache.statistics()["calls"]==1
print("PASS isolated validation cache agrees on valid, invalid and unterminated Galaxy")

# Every standalone rule must resolve against this bundle alone. Check the
# dependency boundary even for queries not reached by the small fixture.
import re
from ums_scenario.frontend.recovery_ast import _worker_vm
with TemporaryDirectory() as folder, patch.dict(os.environ, UMS_AST_CACHE=folder):
    cache.reset()
    normal, worker = _vm(), _worker_vm()
    for name in ("umsUnionListeners", "umsLocalListeners"):
        assert f"function {name}(" in worker.bundle
        assert f"function {name}(" not in normal.bundle
    assert "function umsWidgets(" not in worker.bundle
    assert "function umsIndex(" not in worker.bundle
    # The window query embeds a Galaxy function header in a JS string.
    # Exclude only the header, so a call to a missing SDK helper still fails.
    js = worker.bundle.replace('"void umsWindowFragment() {', '"void fragment() {')
    symbols = set(re.findall(r"\bums[A-Z]\w*", js))
    declared = set(re.findall(r"(?:function|let|const) (ums[A-Z]\w*)", worker.bundle))
    assert symbols - declared <= {"umsSourceInit", "umsSourceInitGlobals", "umsPair"}, symbols - declared
    queries = [
        ("umsDefinedFunctions", ()), ("umsTriggerFactories", ("[]",)),
        ("umsPrivateBoards", ()), ("umsCallSites", ('["Wait"]', False)),
        ("umsWorkerErrors", ()), ("umsTableDeclarations", ()),
    ]
    for name,args in queries:
        assert normal.get(name)(large,*args) == worker.get(name)(large,*args)
    cache.reset()
    reused = _worker_vm()
    for name,args in queries:
        reused.get(name)(large,*args)
    assert reused.context is None and cache.statistics()["disk_hits"] == len(queries)
print("PASS standalone query dependency boundary, full VM equality and disk reuse")

from ums_scenario.frontend.recovery_ast import _large_call_sites, _call_bundle, call_sites
with TemporaryDirectory() as folder, patch.dict(os.environ, UMS_AST_CACHE=folder):
    declaration = "void Local(){}\nvoid Test(){ Local(); Wait(0,0); }"
    query = '["Local","Wait"]'
    for text in (large, declaration, declaration+"void Bad("):
        for hide in (True,False):
            assert _large_call_sites(text,["Local","Wait"],hide)==json.loads(_worker_vm().get("umsCallSites")(text,query,hide))
    assert "function umsDialogBuilders(" not in _call_bundle()
    text = "// 🚀"+"."*2_621_440+"\n"+declaration
    sites = call_sites(text,{"Local","Wait"},exclude_local=True)
    assert sites==[[text.index("Wait"),text.index("Wait")+4,"Wait"]]
    cache.reset()
    assert call_sites(text,{"Wait","Local"},exclude_local=True)==sites
    assert cache.statistics()["disk_hits"]==1
print("PASS independent oversized call-site analysis, UTF-16, local definitions and disk cache")

# A late declaration shadows a call in the first chunk. Keep exact source
# offsets and traversal order, including Unicode in earlier pieces.
piece = "// 🚀"+"."*400_001+"\n"
long_code = piece+"void A(){ Local(); Wait(1,0); }"+piece+"void Local(){Wait(2,0);}"
for hide in (True,False):
    expected = json.loads(_worker_vm().get("umsCallSites")(long_code,query,hide))
    assert _large_call_sites(long_code,["Wait","Local"],hide)==expected
assert _large_call_sites(long_code+"void Bad(){",["Wait"],True) is None

with TemporaryDirectory() as folder, patch.dict(os.environ, UMS_AST_CACHE=folder):
    cache.reset()
    original = threading.stack_size()
    script = "function umsProbe(x,n){return n ? 1+umsProbe(x,n-1) : x.length;}"
    vm = cache.RecoveryQueries(script, False)
    vm.set_stack_limit(64 * 1024)
    assert vm.get("umsProbe")("x"*20_000, 500)==20_500
    assert vm.context is None
    cache.reset()
    assert vm.get("umsProbe")("x"*20_000, 500)==20_500
    assert cache.statistics()["disk_hits"] == 1
    assert vm.context is None
    assert threading.stack_size()==original
print("PASS cross-chunk shadowing, syntax rejection and isolated native stack retry")

# The native module tests cover deadline selection. The host must also
# distinguish a valid null result, a thrown null and an interrupted call.
vm = cache.RecoveryQueries("function umsNull(x){if(x)throw null;return null;}",False)
assert vm.get("umsNull")(False) is None
try:
    vm.get("umsNull")(True)
except cache.core.RecoveryError as exc:
    assert str(exc) == "null"
else:
    raise AssertionError("A JS exception became a valid syntax result")
print("PASS native VM distinguishes diagnostics and exceptions")

from concurrent.futures import ThreadPoolExecutor

engine = cache.core.RecoveryEngine("function f(x) { return x; }", False, 32 << 20, 1 << 20)
with ThreadPoolExecutor(max_workers=4) as pool:
    values = list(pool.map(lambda i: engine.invoke("f", (i,)), range(256)))
assert values == list(range(256))
print("PASS shared Recovery VM serializes concurrent host queries")

# Exercise a real exception from the linked engine. A mock cannot detect
# changed QuickJS error messages or a missing windowless CLI exception base.
assert issubclass(cache.core.RecoveryError, RuntimeError)
vm = cache.RecoveryQueries("function umsDepth(n){return n ? 1+umsDepth(n-1) : 0;}", False)
vm.set_stack_limit(64 * 1024)
with patch.dict(os.environ, UMS_AST_CACHE="off"):
    assert vm.get("umsDepth")(500) == 500
    assert vm.context is None
print("PASS real JS stack exhaustion retries on the large native stack")
