"""Fixed-region emitters may leave a dead handle in a map field."""
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.analysis.vision_registry import observe_map
from ums_scenario.analysis.vision_release import placed_ids
from ums_scenario.fields import generate
from ums_scenario.source import fields
from ums_scenario.templates import Lifecycle
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.vision import verify, verify_cursor

base = """
struct Owner { revealer[4] beam; int score; };
Owner gv_actor;
bool gt_Setup_Func(bool testConds,bool runActions){
    int i;
    VisRevealerCreate(1,RegionFromId(7));
    gv_actor.beam[UnitGetOwner(EventUnit())]=VisRevealerLastCreated();
    gv_actor.score=10;
    VisRevealerDestroy(gv_actor.beam[i]);
    return true;
}
"""
rows = list(fields(base))
assert placed_ids(base,rows,(7,))=={"gv_actor.beam[i0]":(1,4)}
assert not placed_ids(base,rows,(8,))
for extra in ("Use(gv_actor);", "Use(gv_actor.beam[0]);", "Use(gv_actor.beam);",
              "gv_actor.beam[2]=Other();", "RegionSetCenter(RegionFromId(7),p);",
              "VisRevealerCreate(1,RegionFromId(8));gv_actor.beam[1]=VisRevealerLastCreated();"):
    assert not placed_ids(base.replace("return true;",extra+"return true;"),rows,(7,8)),extra
assert not placed_ids(base.replace("gv_actor.beam[Unit","Wait(1,0);gv_actor.beam[Unit"),rows,(7,))
assert not placed_ids(base.replace("UnitGetOwner(EventUnit())","Next()"),rows,(7,))

life=Lifecycle()
scripts=ScriptState()
code,runtime,owners=observe_map({},"",base,scripts,(7,8),life)
adapter,report=generate(base,(),(),expanded=True,scripts=scripts,lifecycle=life,owners=owners,transformed=runtime)
bundle=code+runtime+life.render(adapter)
assert "Supported\trevealer\tgv_actor.beam[i0]" in report, report
assert "Estimated\tVisibility.Exploration" in report
assert verify_cursor([bundle])==1
def check(body):
    seq=list(tokens(body))
    assert verify(seq,pairs(seq),report.splitlines())==1

check(bundle)
for target in ("UMSR50_RememberRelease(h);","umsr50Retired0[(0*4+i0)]=null;",
               "umsr47Recipe[slot]!=4","recipe!=4","gv_actor.beam[i0]==h"):
    assert target in bundle,target
    try:
        check(bundle.replace(target,""))
    except ValueError:
        continue
    raise AssertionError(target)
# A second native destroy exists in the timed fallback. It must remain
# outside the release hook, because its handle was never registered.
timed = base.replace("return true;", "VisRevealArea(1,RegionFromId(7),1.0,false);return true;")
timed_state=ScriptState()
_, combined, _ = observe_map({},"",timed,timed_state,(7,8),Lifecycle(),original=timed)
assert combined.count("UMSR50_RememberRelease(h);")==1
assert verify_cursor([combined],1)==1
for source in (base.replace("VisRevealerDestroy(gv_actor.beam[i]);",""),
               base.replace("return true;","VisRevealerDestroy(null);return true;")):
    state=ScriptState()
    observe_map({},"",source,state,(7,8),Lifecycle(),original=base)
    assert not state.vision_recipes
empty = base.replace("int score;", "int score; revealer[2] unused;")
empty_rows = list(fields(empty))
assert placed_ids(empty,empty_rows,(7,))["gv_actor.unused[i0]"]==(0,0)
for extra in ("Use(gv_actor);", "Use(gv_actor.unused[1]);", "gv_actor.unused[0]=Other();"):
    assert "gv_actor.unused[i0]" not in placed_ids(empty.replace("return true;",extra+"return true;"),empty_rows,(7,))
life=Lifecycle()
state=ScriptState()
code,empty_runtime,owners=observe_map({},"",empty,state,(7,8),life)
adapter,report=generate(empty,(),(),expanded=True,scripts=state,lifecycle=life,owners=owners,transformed=empty_runtime)
assert "VisionEmpty50\tgv_actor.unused[i0]" in report
empty_bundle=code+empty_runtime+life.render(adapter)
check(empty_bundle)
report="\n".join("Unused\trevealer\tgv_actor.unused[i0]\tAST declaration only, no parent copies or escapes"
                 if line.startswith("Supported\trevealer\tgv_actor.unused[i0]\t") else line
                 for line in report.splitlines())
check(empty_bundle)
try:
    check(empty_bundle.replace('UMS_SaveInt("SightRef1_",0);',''))
except ValueError:
    pass
else:
    raise AssertionError("An unused field still requires the declared empty transfer")
print("PASS fixed region proof, retirement and transfer integrity")
