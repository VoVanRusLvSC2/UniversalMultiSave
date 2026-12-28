from ums_scenario.fields import generate
from ums_scenario.presentation import binding_key
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.parser.lexer import tokens, pairs
source = """trigger gt_Init;
int gv_window;
int gv_child;
bool Boot(bool testIt,bool runIt){
    if (!runIt) {return true;}
    DialogCreate(480,240,c_anchorTop,30,40,false);
    gv_window=DialogLastCreated();
    DialogSetImageVisible(DialogLastCreated(),false);
    libNtve_gf_CreateDialogItemCheckBox(DialogLastCreated(),200,50,c_anchorCenter,0,0,StringExternal("Param/Value/ABC"),false);
    gv_child=DialogControlLastCreated();
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    return true;
}
void InitTrigger(){
 gt_Init=TriggerCreate("Boot");
 TriggerAddEventMapInit(gt_Init);
}
void InitMap(){InitTrigger();}
"""
code,report=generate(source,(),(),expanded=True)

def verify(script, inventory):
    stream = list(tokens(script))
    verify_live_owners(stream, pairs(stream), inventory.splitlines())


claim = "FixedBuilder50\tDialog\tgv_window\tgv_child"
assert claim in report
verify(code, report)
for script, inventory in (
    (code.replace("&& gv_window<=0", "&& gv_window<0"), report),
    (code, report.replace(claim, "")),
    (code, report.replace(claim, claim+",gv_extra")),
    (code, report.replace("Supported\tControl\tgv_child", "Partial\tControl\tgv_child")),
):
    assert (script, inventory) != (code, report)
    try:
        verify(script, inventory)
    except ValueError:
        continue
    raise AssertionError("Corrupt startup family accepted")
print("PASS startup builder ownership, preparation and readback guards")

for action in (
    'DialogDestroy(gv_window);',
    'DialogDestroy(DialogLastCreated());',
    'Other(gv_window);',
    'DialogSetTitle(gv_window,StringToText("new"));',
    'DialogControlCreate(gv_window,c_triggerControlTypeImage);',
    'DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);',
):
    modified = source.replace("    return true;", "    "+action+" return true;")
    assert "FixedBuilder50" not in generate(modified, (), (), expanded=True)[1], action
print("PASS anonymous children, escapes, untracked setters and destruction stay open")

# Deliberately use reverse alphabetical order to catch a sorted roster.
child = source[source.index('    libNtve'):source.index('    DialogSetVisible')]
double = source.replace('int gv_child;', 'int gv_child;\nint gv_alpha;')
double = double.replace(child, child+child.replace('gv_child','gv_alpha'))
script, inventory = generate(double, (), (), expanded=True)
assert claim+",gv_alpha" in inventory
verify(script, inventory)
try:
    verify(script, inventory.replace('gv_child,gv_alpha', 'gv_alpha,gv_child'))
except ValueError as exc:
    assert "child order" in str(exc)
else:
    raise AssertionError("Reordered overlapping controls accepted")
print("PASS startup siblings preserve constructor order")

# Before publishing a handle the GUI can set a typed property on the
# last-created control. An unknown action could change that cursor.
decorated = source.replace(
    "    gv_window=DialogLastCreated();\n    DialogSetImageVisible(DialogLastCreated(),false);",
    "    DialogSetImageVisible(DialogLastCreated(),false);\n    gv_window=DialogLastCreated();")
decorated = decorated.replace("    gv_child=DialogControlLastCreated();", """
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);
    gv_child=DialogControlLastCreated();""")
script, inventory = generate(decorated, (), (), expanded=True)
assert claim in inventory, inventory
verify(script,inventory)
for action in ("Unknown();","Wait(1.0,1);","DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);",
               "gv_child=DialogControlLastCreated();","DialogControlDestroy(DialogControlLastCreated());"):
    broken = decorated.replace("    gv_child=", "    "+action+" gv_child=")
    assert "FixedBuilder50" not in generate(broken, (), (), expanded=True)[1], action
print("PASS typed cursor setters between construction and handoff, intervening actions rejected")

# Member names are scoped by the owning record. A different root with
# the same member spelling must fail packed verification.
record = double.replace("int gv_child;\nint gv_alpha;",
    "struct Panel { int child; };\nPanel gv_left;\nPanel gv_right;")
record = record.replace("gv_child","gv_left.child").replace("gv_alpha","gv_right.child")
script, inventory = generate(record, (), (), expanded=True)
assert "FixedBuilder50\tDialog\tgv_window\tgv_left.child,gv_right.child" in inventory, inventory
verify(script, inventory)
try:
    verify(script, inventory.replace("gv_left.child,gv_right.child","gv_right.child,gv_left.child"))
except ValueError as exc:
    assert "child order" in str(exc)
else:
    raise AssertionError("Lost record root")
print("PASS startup packed verification compares record roots and allocation order")

# Relative links must point from an earlier sibling to the current cursor.
link = "DialogControlSetPositionRelative(gv_left.child,PlayerGroupAll(),c_anchorTop,DialogControlLastCreated(),c_anchorTop,0,0);"
def roster(action):
    case = record.replace("    DialogSetVisible", "    "+action+"\n    DialogSetVisible")
    return index(case)["widgets"]["eagerChildren"]

assert roster(link) == [["gv_window", ["gv_left.child", "gv_right.child"]]], roster(link)
for change in ("gv_other.child", "gv_right.child", "Unknown()"):
    assert not roster(link.replace("gv_left.child", change))
assert not roster(link.replace("0,0", "Other(),0"))
assert not index(record.replace("gv_right.child", "gv_left.child"))["widgets"]["eagerChildren"]
unsafe = record.replace('StringExternal("Param/Value/ABC")', 'UnknownCaption()')
assert not index(unsafe)["widgets"]["eagerChildren"]
print("PASS relative links require distinct ordered siblings and closed arguments")

# A preset creates each child separately, after the window itself.
preset = record.replace("trigger gt_Init;", """trigger gt_Init;
void Panel() {
    DialogCreate(480,240,c_anchorTop,30,40,false);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
}""").replace("    DialogCreate(480,240,c_anchorTop,30,40,false);\n    gv_window", "    Panel();\n    gv_window")
preset = preset.replace("int gv_window;", "struct Window { int id; };\nWindow gv_window;").replace("gv_window=", "gv_window.id=")
preset = preset.replace("    gv_window.id=DialogLastCreated();\n    DialogSetImageVisible(DialogLastCreated(),false);", "    DialogSetImageVisible(DialogLastCreated(),false);\n    gv_window.id=DialogLastCreated();")
preset = preset.replace("    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);\n    return true;", "    return true;")
script, inventory = generate(preset, (), (), expanded=True)
assert "FixedBuilder50\tDialog\tgv_window.id\tgv_left.child,gv_right.child" in inventory
assert "WindowPreset\tgv_window.id\tPanel\tgv_left.child,gv_right.child" in inventory
verify(script, inventory)
left, right = ("UMSX_Child"+binding_key(n, "Control")+"();" for n in ("gv_left.child","gv_right.child"))
assert left in script and right in script
swapped = script.replace(left,"SWAP();").replace(right,left).replace("SWAP();",right)
try:
    verify(swapped, inventory)
except ValueError as exc:
    assert "child order" in str(exc)
else:
    raise AssertionError("Reordered preset calls accepted")
print("PASS split factories require actual parent and child preparation order")

# Explicit parent arguments and the implicit cursor refer to the same
# single startup allocation. A second identically named factory is distinct.
named = source.replace("ItemCheckBox(DialogLastCreated()", "ItemCheckBox(gv_window").replace(
    "DialogSetVisible(DialogLastCreated()", "DialogSetVisible(gv_window")
script, inventory = generate(named, (), (), expanded=True)
assert claim in inventory, inventory
verify(script, inventory)
extra = next(line for line in named.splitlines() if "CreateDialogItem" in line)
for bad in (named + "void Later(){" + extra + "}",
            named.replace("gv_window,200", "gv_other,200"),
            named.replace("DialogSetVisible(gv_window", "DialogSetVisible(gv_other"),
            named.replace("gv_window,200", "Other(gv_window),200")):
    assert "FixedBuilder50" not in generate(bad, (), (), expanded=True)[1]
print("PASS named startup parent ties every direct constructor to its exact AST site")

from ums_scenario.templates import galaxy

retained = galaxy("RetainDialog") + "\n" + source.replace(
    "    if (!runIt)", "    const int upper=3;\n    if (!runIt)").replace(
    "    DialogCreate", "    UISetCursorVisible(PlayerGroupAll(),true);\n    DialogCreate")
retained += "\nvoid Close(){UMSL47_HideDialog(gv_window);}"
script, inventory = generate(retained, (), (), expanded=True)
marker = "FixedHide50\tDialog\tgv_window"
assert claim in inventory and marker in inventory
assert "UISetCursorVisible" not in script
verify(retained + script, inventory)
for invalid in (
    retained.replace("handleId>0", "handleId>1"),
    retained.replace("upper=3","upper=Unknown()"),
    retained.replace("PlayerGroupAll(),true);\n    DialogCreate", "OtherGroup(),true);\n    DialogCreate"),
    retained.replace("HideDialog(gv_window)", "HideDialog(gv_window,0)"),
    retained.replace("HideDialog(gv_window)", "HideDialog(gv_window); Other(gv_window)"),
    retained.replace("HideDialog(gv_window)", "HideDialog(gv_window); DialogDestroy(gv_window)"),
):
    assert invalid!=retained and claim not in generate(invalid, (), (), expanded=True)[1]
for invalid, log in (
    (retained.replace("handleId>0","handleId>1"),inventory),
    (retained,inventory.replace(marker,"")),
    (retained.replace("HideDialog(gv_window)", "HideDialog(gv_other)"),inventory),
):
    try:
        verify(invalid + script, log)
    except ValueError as exc:
        assert "retained startup" in str(exc)
    else:
        raise AssertionError("Corrupt retention proof accepted")
print("PASS retained startup window requires an exact helper, direct calls and closed ownership")
