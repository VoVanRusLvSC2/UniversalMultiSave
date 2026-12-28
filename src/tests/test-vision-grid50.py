"""An immutable named lookup can certify only a closed set of assignments."""
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.analysis.vision_grids import named_grids
from ums_scenario.analysis.vision_registry import observe_map
from ums_scenario.fields import generate
from ums_scenario.templates import Lifecycle
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.vision import verify

base = """
revealer[2][4] gv_view;
int[2] gv_next;
bool gt_Setup_Func(bool testConds,bool runActions){
    int i;
    VisRevealerCreate(1,RegionFromName("Area"));
    gv_view[0][gv_next[0]]=VisRevealerLastCreated();
    gv_next[0]+=1;
    VisRevealerDestroy(gv_view[1][i]);
    gv_view[1][i]=null;
    return true;
}
"""
scripts = ScriptState(region_names=("Area",))
assert named_grids(base,scripts)=={"gv_view":["Area"]}
for old,new in (
    ('"Area"', '"Other"'),
    ('"Area"', 'label'),
    ("gv_next[0]]", "Next()]"),
    ("gv_view[1][i]=null;", "gv_view[1][0]=null;"),
    ("gv_view[1][i]=null;", "Wait(1,0);gv_view[1][i]=null;"),
    ("gv_view[0][gv_next", "Wait(0,0);gv_view[0][gv_next"),
    ("return true;", 'Unknown(RegionFromName("area"));return true;'),
    ("return true;", 'Unknown(RegionFromId(7));return true;'),
    ("return true;", "Unknown(gv_view[0][1]);return true;"),
    ("return true;", "gv_view[1][i]=GetAnotherSource();return true;"),
    ("int i;", "int i;int VisRevealerCreate;"),
):
    assert old in base and not named_grids(base.replace(old,new),scripts),new

life=Lifecycle()
code,runtime,owners=observe_map({},"",base,scripts,(7,),life)
adapter,report=generate(base,(),(),expanded=True,scripts=scripts,lifecycle=life,owners=owners,transformed=runtime)
bundle=code+runtime+life.render(adapter)
assert "Supported\trevealer\tgv_view[i0][i1]" in report
assert "Estimated\tVisibility.Exploration" in report
def check(body,inventory):
    seq=list(tokens(body))
    assert verify(seq,pairs(seq),inventory.splitlines())==1

check(bundle,report)
for target in ("slot=UMSR47_Find(gv_view[i0][i1]);","gv_view[i0][i1]=umsr47Live[slot];",
               'UMS_LoadInt(key+"i1")!=i1', "umsr47Area[slot]!=UMSR47_Placed(recipe)",
               "umsr47Active[slot]!=UMS_LoadBool(key)", "umsr47Player[slot]!=owner", "n!=count"):
    assert target in bundle,target
    try:
        check(bundle.replace(target,""),report)
    except ValueError:
        continue
    raise AssertionError(target)
print("PASS vision grid ownership, escaped references and damaged transfer rejection")
