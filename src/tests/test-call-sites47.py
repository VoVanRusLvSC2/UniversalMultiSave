"""Lightweight instrumentation must agree with Recovery's full call tree."""
from ums_scenario.frontend.recovery_ast import index, call_sites
from ums_scenario.analysis.vision_registry import HOOKS, _observe

src = """// \U0001f7e2 RegionRect()
void f() {
    string s="RegionCircle()";
    /* \U0001f514 VisRevealerEnable() */
    VisRevealerCreate(1,RegionCircle(RegionEntireMap(),1.0),true);
    FooRegionRect();
}"""
tree = index(src)
assert not tree["errors"]
want = [(i, name) for i,_,_,name,_ in tree["calls"] if name in HOOKS]
got = [(i, name) for i,_,name in call_sites(src, HOOKS)]
assert sorted(want) == sorted(got) and len(got)==3, (want,got)
expected = src
for i,name in sorted(want, reverse=True):
    expected = expected[:i]+"UMSR47_"+expected[i:]
assert _observe(src)==expected
assert _observe("void f(){RegionCircle(;}") is None
assert _observe("void f(){RegionEntireMap();int late;}") is None
assert _observe(expected)==expected
print("PASS direct worker calls agree with full Recovery on nested calls, Unicode and trivia")
