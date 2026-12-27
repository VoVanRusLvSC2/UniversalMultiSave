from ums_scenario.fields import generate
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
