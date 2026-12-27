"""Fault injection against the assembled lifecycle, not only individual helpers."""
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.analysis.vision_registry import observe_map
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.templates import Lifecycle
from ums_scenario.verification.vision import verify, verify_cursor

for alias in ("", 'DataTableSetRevealer(true,"Alias",gv_sight[1]);'):
    original = """
revealer[3] gv_sight;
bool gt_Setup_Func(bool testConds,bool runActions){
    gv_sight[1]=VisRevealerCreate(1,RegionFromId(7));
    """+alias+"""
    return true;
}
"""
    lifecycle = Lifecycle()
    scripts = ScriptState()
    code, runtime, owners = observe_map({}, "", original, scripts, (7,), lifecycle)
    adapter, report = generate(original, (), (), expanded=True, scripts=scripts,
                               lifecycle=lifecycle, owners=owners, transformed=runtime)
    bundle = code + runtime + lifecycle.render(adapter)
    def audit(text, rows):
        stream = list(tokens(text))
        return verify(stream,pairs(stream),rows.splitlines())

    assert audit(bundle,report)==1
    assert verify_cursor([code, runtime])==1
    for bad in (runtime.replace("umsr47MapLast=h;", "umsr47MapLast=null;"),
                runtime.replace("umsr47Override=false;", ""),
                runtime+"void Delayed(){VisRevealerDestroy(VisRevealerLastCreated());}"):
        try:
            verify_cursor([code, bad])
        except ValueError:
            continue
        raise AssertionError("altered cursor helper accepted")
    for target in ("UMSR47_ValidateVision())", "UMSR47_LoadVision();",
                   "VisRevealerDestroy(umsr47Pending[i])", "umsr47Pending[i]=h;",
                   'UMS_SaveInt("SightCursor50"', 'UMSR47_RestoreCursor(umsr47PriorCursor)',
                   'UMSR47_RestoreCursor(umsr47Live[', 'cursor>total', 'flag!="0"', "UMSR47_AbortVision(i-1,"):
        assert target in bundle
        try:
            audit(bundle.replace(target,"Lost"+target),report)
        except ValueError:
            continue
        raise AssertionError("altered lifecycle accepted "+target)
    print("PASS checked capture, validation, abort and commit", "with table" if alias else "without table")
