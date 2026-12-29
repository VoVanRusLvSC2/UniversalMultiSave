"""A same-line escape invalidates compact owner evidence, even next to publication."""
from ums_scenario.analysis.vision import regions

source = """
struct Fog { revealer[8] beam; };
Fog gv_stage;
void Begin(int player) {
    VisRevealerCreate(player, RegionFromId(7));
    gv_stage.beam[player] = VisRevealerLastCreated();
}
"""
expected = {"gv_stage.beam[i0]": (8, "player", "RegionFromId(7)")}
assert regions(source) == expected
assert regions(source.replace("RegionFromId(7)", "RegionFromId( /* id */ 7 )")) == expected
assert regions(source.replace("gv_stage", "state")) == {"state.beam[i0]": expected["gv_stage.beam[i0]"]}
assert regions(source + "// VisRevealerEnable(gv_stage.beam[3], true);") == expected
mixed = source + "revealer remaining;"
assert regions(mixed) == expected
assert not regions(mixed, require_complete=True)
for action in (
    "Use(gv_stage);",
    "Take(gv_stage.beam[player]);",
    "gv_stage.beam[player] = null;",
    "VisRevealerEnable(gv_stage.beam[player], false);",
):
    assert not regions(source.replace("LastCreated();", "LastCreated(); " + action)), action
assert not regions(source.replace("beam[player]", "beam[0]"))
assert not regions(source.replace("gv_stage.beam[player] =", "DoSomething(); gv_stage.beam[player] ="))
assert not regions(source + "void VisRevealerCreate(int p, region r) {}")
print("PASS compact vision requires a single unaliased publication for the same player")
