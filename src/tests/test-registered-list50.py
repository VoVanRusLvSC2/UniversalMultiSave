"""A registered list must keep its constructor, exact listener and seat journal."""
from collections import Counter
from types import SimpleNamespace
import xml.etree.ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import permanent_triggers
from ums_scenario.presentation import observe_actions
from ums_scenario.verification.registered_controls import verify as verify_registered
from ums_scenario.verification.list_controls import verify_rows
from ums_scenario.templates import galaxy
from ums_scenario.presentation import binding_key
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.registered_effects import isolated_effects, registered_profiles
from ums_scenario.verification.graph_controls import covered_operations
from ums_scenario.verification.click_routes import verify_click_routes
from ums_scenario.parser.lexer import tokens, pairs

source = """
int gv_host;
int gv_list;
trigger gt_pick;
bool Pick(bool c,bool a) {
    if (EventDialogControl()==gv_list) { return true; }
    return false;
}
void Build() {
    DialogCreate(500,500,c_anchorCenter,0,0,false);
    gv_host=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypePulldown);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTopLeft,0,0);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),100,60);
    gv_list=DialogControlLastCreated();
    DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("Path/One"));
    DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("Path/Two"));
    DialogControlSelectItem(DialogControlLastCreated(),PlayerGroupAll(),1);
    return;
}
void InitMap() {
    gt_pick=TriggerCreate("Pick");
    TriggerAddEventDialogControl(gt_pick,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeSelectionChanged);
}
"""


def resolve(code, others=()):
    clicks = {}
    effects = isolated_effects(index(code)["widgets"], others, clicks)
    scripts = SimpleNamespace(registered_effects=effects, registered_clicks=clicks)
    report = []
    profiles = registered_profiles([("gv_list","Control",())], scripts,
        {"gv_host":("",),"gv_list":("gv_host",)}, {}, {"gv_list"}, covered_operations,
        {"gt_pick":"Pick"}, report)
    if not profiles:
        return []
    native, owner, writes = profiles["gv_list"]
    report.append(f"RegisteredControl49\tControl\tgv_list\t{owner}\t{native}\t{writes}")
    return report


def verify(code, report):
    stream = list(tokens(code))
    verify_click_routes(stream, pairs(stream), report)


for kind in ("Pulldown", "ListBox"):
    code = source.replace("Pulldown", kind)
    report = resolve(code)
    assert report and report[1].startswith("RegisteredSelection50\tControl\tgv_list\t"), report
    verify(code, report)
    for old, new in (("SelectionChanged","Click"), ("==gv_list","==gv_other"),
                     ("c_invalidDialogControlId","gv_list"), ('"Pick"', '"Other"')):
        try:
            verify(code.replace(old, new), report)
        except ValueError:
            continue
        raise AssertionError(old)

for old, new in (("PlayerGroupAll()", "PlayerGroupSingle(2)"), ("SelectionChanged","Click"),
                 ('StringExternal("Path/Two")', 'Unknown()'), ("All(),1);","All(),3);"),
                 ("    return;", "    Escape(DialogControlLastCreated());"),
                 ("    return;", "    Escape(gv_list);")):
    assert old in source and not resolve(source.replace(old, new)), new
assert not resolve(source, ["Other(gv_list);"])
print("PASS registered lists, ordered rows, wildcard selection and rejected listener or cursor changes")

key = binding_key("gv_list", "Control")
packed = galaxy("GraphControl49")+source.replace("gv_list=DialogControlLastCreated();",
    f'gv_list=UMSL47_Claim("{key}",true,UMSL47_DialogControlLastCreated());').replace(
        "DialogControlAddItem(", "UMSX_AddItem(")
report = resolve(source)


def validate(text):
    verify_rows([t.text for t in tokens(text)], report, {"gv_list"})


validate(packed)
for a, b in (("Path/One","Path/Two"), ("UMSX_AddItem(", "DialogControlAddItem("),
             ("All(),1);","All(),2);"), ("ObservedRows48","Missing"), ("gv_list=UMSL47","gv_other=UMSL47")):
    assert a in packed
    try:
        validate(packed.replace(a,b))
    except ValueError:
        continue
    raise AssertionError(a)
print("PASS packed list rows require original writer, target, label order, default choice and readback")

# Run the actual include rewriting and the generated preflight together.
src = source.replace("void InitMap()", "void gt_pick_Init()").replace("Pick", "gt_pick_Func")
src += """
void Drop(){DialogDestroy(gv_host);}
void InitTriggers(){gt_pick_Init();}
void InitMap(){InitTriggers();}
"""
files = {"ui":src}
state = scan_scripts(ET.fromstring("<TriggerData/>"), "", files)
state.external_triggers = permanent_triggers(src)
code, inventory = generate("", [], [], expanded=True, scripts=state)
assert "Supported\tControl\tgv_list\t" in inventory
text = observe_actions(files["ui"], {}, Counter(), {})+"\n"+code
stream = list(tokens(text))
verify_registered(stream, pairs(stream), inventory.splitlines())
verify_click_routes(stream, pairs(stream), inventory.splitlines())
for marker in ("RegisteredSelection50", "RegisteredRows50", "WidgetPreflight"):
    incomplete = [r for r in inventory.splitlines() if not r.startswith(marker+"\tControl\tgv_list\t")]
    try:
        verify_registered(stream, pairs(stream), incomplete)
    except ValueError:
        continue
    raise AssertionError(marker)
print("PASS generated list factory and reader require row, event and parent evidence")

# A later conditional can be skipped. Never let it mask a read of the
# incoming cursor after both branches have joined.
branch = source.replace("void Build() {", "void Build() {\n    if (true) {").replace("    return;", """
    }
    if (false) {
        DialogCreate(500,500,c_anchorCenter,0,0,false);
        DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    }
    return;""")
assert resolve(branch)
assert not resolve(branch.replace("    return;", "    Escape(DialogControlLastCreated());"))
assert not resolve(branch.replace("if (false)", "if (Unknown())"))
assert not resolve(branch.replace("500,500", "ReadCursor(),500"))
print("PASS conditional list publication checks both the sibling prefix and fallthrough")

for old, new in (("UMSF50_ListCapture(k,gv_list", "UMSF50_ListCapture(k,gv_other"),
                 ("Missing list label", "Changed guard")):
    assert old in text
    changed = list(tokens(text.replace(old, new)))
    try:
        verify_registered(changed, pairs(changed), inventory.splitlines())
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS a wrong list capture target or damaged capture guard fails packed verification")


def move_claim(program, offset):
    publication = "    gv_list=DialogControlLastCreated();\n"
    body = program.replace(publication,"")
    first = body.index("    DialogControlAddItem(")
    rows = body[first:].splitlines(keepends=True)
    rows.insert(offset, publication)
    return body[:first]+"".join(rows)


for kind in ("ListBox", "Pulldown"):
    for offset in (1, 2, 3):
        case = move_claim(src.replace("Pulldown", kind), offset)
        files = {"ui":case}
        state = scan_scripts(ET.fromstring("<TriggerData/>"), "", files)
        state.external_triggers = permanent_triggers(case)
        code, inventory = generate("", [], [], expanded=True, scripts=state)
        assert "Supported\tControl\tgv_list\t" in inventory, inventory[:450]
        output = observe_actions(files["ui"], {}, Counter(), {})+"\n"+code
        candidate = list(tokens(output))
        verify_registered(candidate, pairs(candidate), inventory.splitlines())
        verify_click_routes(candidate, pairs(candidate), inventory.splitlines())
        evidence, = [r for r in inventory.splitlines() if r.startswith("RegisteredRows50\t")]
        assert evidence.endswith("\t"+str(offset))
        for bad in (evidence.rsplit("\t",1)[0], evidence+"\t0", evidence[:-1]+"4"):
            try:
                verify_rows([t.text for t in candidate], [bad], {"gv_list"})
            except ValueError:
                continue
            raise AssertionError(bad)
for offset in (1,2,3):
    case=move_claim(source,offset)
    for old,new in (("StringExternal", "UserText"), ("PlayerGroupAll()", "PlayerGroupSingle(2)"),
                    ("c_triggerControlTypePulldown","c_triggerControlTypeButton"),
                    ("All(),1);","All(),9);"), ('"Path/One"', 'GetText()')):
        assert not resolve(case.replace(old,new)), new
print("PASS list publication before, between and after localized rows with exact packed order")

# Handwritten globals are bound by declaration, without editor naming conventions.
custom = src.replace("gv_host","choicePanel").replace("gv_list","customChoice")
files = {"ui":custom}
state = scan_scripts(ET.fromstring("<TriggerData/>"), "", files)
state.external_triggers = permanent_triggers(custom)
code, inventory = generate("", [], [], expanded=True, scripts=state)
assert "Supported\tDialog\tchoicePanel\tRegistered window surface" in inventory
assert "Supported\tControl\tcustomChoice\tRegistered stock control" in inventory
assert "int customChoice;" not in code and files["ui"].count("int customChoice;")==1
text = observe_actions(files["ui"], {}, Counter(), {}) + "\n" + code
stream = list(tokens(text))
verify_registered(stream, pairs(stream), inventory.splitlines())
verify_click_routes(stream, pairs(stream), inventory.splitlines())
for unsafe in (custom+"void Other(int customChoice){}",
               custom+"void Other(){int customChoice;}",
               custom+"int DialogControlLastCreated(){return 2;}",
               custom+"int customChoice;",
               custom.replace("int customChoice;", "string customChoice;"),
               custom.replace("DialogControlLastCreated();","DialogControlLastCreated(1);")):
    details = index(unsafe)["widgets"]
    assert not any(name=="customChoice" for name,*_ in details["widgetOwners"])
print("PASS custom names retain constructor, selection and slot evidence without accepting ambiguous names")


# An early publication is common in editor output. It does not consume the
# cursor, but all subsequent layout setters have to remain attached to it.
for kind in ("Pulldown", "ListBox"):
    claim = "    gv_list=DialogControlLastCreated();\n"
    case = src.replace("Pulldown", kind).replace(claim, "")
    start = case.index("    DialogControlSetPosition")
    case = case[:start] + claim + "    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);\n" + case[start:]
    files = {"ui":case}
    state = scan_scripts(ET.fromstring("<TriggerData/>"), "", files)
    state.external_triggers = permanent_triggers(case)
    generated, inventory = generate("", [], [], expanded=True, scripts=state)
    assert "Supported\tControl\tgv_list\t" in inventory, inventory[:380]
    assert "ListLayout50\tControl\tgv_list\t" in inventory
    packed = observe_actions(files["ui"], {}, Counter(), {})+"\n"+generated
    stream = list(tokens(packed))
    verify_registered(stream, pairs(stream), inventory.splitlines())
    for old,new in (("100,60","101,60"),("All(),true","All(),false"),("All(),100","Single(1),100"),
                    ("c_anchorTopLeft","c_anchorCenter"),("Path/One","Path/Changed")):
        assert old in packed
        try:
            verify_rows([t.text for t in tokens(packed.replace(old,new))],inventory.splitlines(),{"gv_list"})
        except ValueError:
            continue
        raise AssertionError(old)
print("PASS published lists retain verified placement before localized rows")
