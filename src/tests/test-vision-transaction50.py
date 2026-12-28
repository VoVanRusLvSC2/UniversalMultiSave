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
                runtime.replace("UMSR47_LinkArea(slot);", ""),
                runtime.replace("UMSR47_UnlinkArea(slot);", ""),
                runtime.replace("umsr47Previous[i]=previous;", ""),
                runtime+"void Delayed(){VisRevealerDestroy(VisRevealerLastCreated());}"):
        try:
            verify_cursor([code, bad])
        except ValueError:
            continue
        raise AssertionError("altered cursor helper accepted")
    for target in ("UMSR47_ValidateVision())", "UMSR47_LoadVision();",
                   "VisRevealerDestroy(umsr47Pending[i])", "umsr47Pending[i]=h;",
                   'UMS_SaveInt("SightCursor50"', 'UMSR47_RestoreCursor(umsr47PriorCursor)',
                   'UMSR47_RestoreCursor(umsr47Live[',
                   'UMS_SaveInt("SightLinks50"', 'umsr47HasSuccessor[peer]=true',
                   'area=umsr47PendingArea[peer]', 'cursor>total', 'flag!="0"', "UMSR47_AbortVision(i-1,"):
        assert target in bundle
        try:
            audit(bundle.replace(target,"Lost"+target),report)
        except ValueError:
            continue
        raise AssertionError("altered lifecycle accepted "+target)
    print("PASS checked capture, validation, abort and commit", "with table" if alias else "without table")

# Anonymous observers have no global slot or table entry to drive discovery.
from ums_scenario.frontend.recovery_ast import anonymous_vision
for area in ("RegionFromId(7)", "RegionEntireMap()", "RegionPlayableMap()",
             "RegionRect(0,0,8,8)", "RegionCircle(Point(2,3),1.0)"):
    original = """// 🟢 unassigned source
bool gt_Open_Func(bool testConds,bool runActions){
    VisRevealerCreate(1,"""+area+""");
    VisRevealerDestroy(VisRevealerLastCreated());
    return true;
}
"""
    life = Lifecycle()
    state = ScriptState()
    code, runtime, owners = observe_map({}, "", original, state, (7,), life)
    assert not owners and life.capture==["UMSR47_SaveVision();"]
    assert "UMSR47_VisRevealerDestroy(UMSR47_VisRevealerLastCreated())" in code
    if area=="RegionPlayableMap()":
        assert "UMSR47_CreatePlayableVision(1,RegionPlayableMap())" in code
        assert "UMSR47_Tag(area,2)" in runtime
    else:
        assert "UMSR47_VisRevealerCreate(1," in code
    adapter, rows = generate(original, (), (), expanded=True, scripts=state,
                             lifecycle=life, owners=owners, transformed=runtime)
    assert audit(code+runtime+life.render(adapter),rows)==1
    assert verify_cursor([code,runtime])==1
for source in (
    "void Run(){VisRevealerCreate(1,RegionFromId(9));}",
    "void Run(){VisRevealerCreate(1,CustomRegion());}",
    "void Run(){VisRevealerCreate(1,RegionCircle(3));}",
    "void Run(){Give(VisRevealerCreate(2,RegionEntireMap()));}",
    "region RegionEntireMap(){return null;} void Run(){VisRevealerCreate(1,RegionEntireMap());}",
):
    assert anonymous_vision(source,(7,)) is None
print("PASS fieldless sources, playable bounds, placed IDs, shadowed and unknown constructors")
