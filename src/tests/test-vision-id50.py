"""Fixed-region emitters may leave a dead handle in a map field."""
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.analysis.vision_registry import observe_map
from ums_scenario.analysis.vision_release import placed_ids, verified_whole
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
              "VisRevealerCreate(1,RegionFromId(9));gv_actor.beam[1]=VisRevealerLastCreated();"):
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

# Whole-map sources are independent of unrelated mutable placed regions.
entire = base.replace("RegionFromId(7)", "RegionEntireMap()").replace(
    "VisRevealerDestroy(gv_actor.beam[i]);",
    "VisRevealerEnable(gv_actor.beam[i],false);RegionSetCenter(RegionFromId(7),p);")
path = "gv_actor.beam[i0]"
assert placed_ids(entire,rows,(7,)) == {path:(1,1)}
for extra in ("Use(RegionEntireMap());", "Use(gv_actor);", "Use(VisRevealerLastCreated());",
              "VisRevealerDestroy(gv_actor.beam[i]);", "VisRevealerEnable(gv_actor.beam[i],Other());",
              "VisRevealerCreate(1,RegionFromId(7));gv_actor.beam[i]=VisRevealerLastCreated();"):
    assert not placed_ids(entire.replace("return true;", extra+"return true;"),rows,(7,)), extra
entire_state=ScriptState()
entire_life=Lifecycle()
entire_code,entire_runtime,entire_owners=observe_map({}, "", entire, entire_state,(7,),entire_life)
entire_adapter,entire_report=generate(entire,(),(),expanded=True,scripts=entire_state,
    lifecycle=entire_life,owners=entire_owners,transformed=entire_runtime)
entire_bundle=entire_code+entire_runtime+entire_life.render(entire_adapter)
assert "Supported\trevealer\t"+path+"\tWhole-map" in entire_report, entire_report
def check_entire(text, evidence):
    stream=list(tokens(text))
    assert verify(stream,pairs(stream),evidence.splitlines())==1
check_entire(entire_bundle,entire_report)
for token in ("Missing whole-map vision", "recipe!=1 || umsr47Recipe[slot]", "IntToString(slot))!=1"):
    assert token in entire_bundle,token
    try:
        check_entire(entire_bundle.replace(token,"invalid"),entire_report)
    except ValueError:
        continue
    raise AssertionError(token)
for script in (entire,entire.replace("VisRevealerEnable(gv_actor.beam[i],false);","")):
    state=ScriptState()
    state.rows=list(fields(entire))
    library='include "TriggerLibs/NativeLib"\n'+script
    observe_map({"lib":library},"","",state,(7,),Lifecycle(),original=entire)
    assert bool(state.vision_recipes)==(script==entire)
# Helper clones must not change another field's proof. Equal call counts
# cannot detect a flipped flag, a different seat or reversed toggles.
helper = """revealer other;
void helper(){
    VisRevealerCreate(1,RegionFromId(7));
    other=VisRevealerLastCreated();
    VisRevealerDestroy(other);
}
"""
toggle = "VisRevealerEnable(gv_actor.beam[i],false);"
pair = toggle+toggle.replace("false","true")
author = entire.replace(toggle,pair)+helper
worker = author.replace("int i;", "int i;unit uwEventUnit;uwEventUnit=EventUnit();").replace(
    "UnitGetOwner(EventUnit())","UnitGetOwner(uwEventUnit)")
clone = helper[helper.index("void"):].replace("helper","clone")
assert verified_whole(author,rows,(worker,clone)) == {path:(1,1)}
for changed in (worker.replace(toggle,toggle.replace("false","true")),
                worker.replace(pair,toggle.replace("false","true")+toggle),
                worker.replace("beam[i]","beam[0]"), worker.replace(toggle,toggle*2),
                worker.replace("uwEventUnit=EventUnit();","uwEventUnit=null;"),
                worker.replace("uwEventUnit=EventUnit();","uwEventUnit=EventUnit();uwEventUnit=null;"),
                worker+"void escape(){Use(gv_actor);}"):
    assert not verified_whole(author,rows,(changed,clone))
print("PASS whole-map emitter, lifecycle completeness and unrelated placed region writes")

second = "VisRevealerCreate(1,RegionFromId(8));gv_actor.beam[(i*2)]=VisRevealerLastCreated();"
guard = "if ((gv_actor.beam[i]!=null)) {VisRevealerDestroy(gv_actor.beam[i]);gv_actor.beam[i]=null;}"
multi = base.replace("VisRevealerDestroy(gv_actor.beam[i]);", guard+second)
assert placed_ids(multi,rows,(7,8,9))=={path:(2,(4,5))}
assert not placed_ids(multi,rows,(7,))
assert not placed_ids(multi.replace("(i*2)","(i*Next())"),rows,(7,8))
for invalid in (guard.replace("[i]);","[1]);"),guard.replace("=null;}","=null;Reward();}"),
                guard+"else {Reward();}",guard.replace("!=","==")):
    assert not placed_ids(multi.replace(guard,invalid),rows,(7,8))
moved = multi+"void Move(){RegionSetCenter(RegionFromId(7),p);}"
assert not placed_ids(moved,rows,(7,8),(8,))
assert placed_ids(moved,rows,(7,8),(7,8))=={path:(2,(4,5))}
assert not placed_ids(moved.replace("RegionSetCenter","RegionAddRegion"),rows,(7,8),(7,8))
multi_state=ScriptState()
multi_life=Lifecycle()
multi_code,multi_runtime,multi_owners=observe_map({},"",multi,multi_state,(7,8,9),multi_life)
multi_adapter,multi_report=generate(multi,(),(),expanded=True,scripts=multi_state,
    lifecycle=multi_life,owners=multi_owners,transformed=multi_runtime)
multi_bundle=multi_code+multi_runtime+multi_life.render(multi_adapter)
assert "VisionRetired50\t"+path+"\t4,5" in multi_report
check_entire(multi_bundle,multi_report)
for token in ("umsr47Recipe[slot]!=5","recipe!=5","IntToString(slot))!=5"):
    assert token in multi_bundle,token
    try:
        check_entire(multi_bundle.replace(token,"true"),multi_report)
    except ValueError:
        continue
    raise AssertionError(token)
for bad in ("4","4,4","4,6","5,4","2,5"):
    try:
        check_entire(multi_bundle,multi_report.replace(path+"\t4,5",path+"\t"+bad))
    except ValueError:
        continue
    raise AssertionError(bad)
print("PASS closed region alternatives, guarded release and all three packed checks")
