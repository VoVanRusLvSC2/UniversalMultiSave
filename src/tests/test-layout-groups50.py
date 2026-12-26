"""A later image anchors several siblings. The same locals stage another row."""
from ums_scenario.analysis.overwritten_controls import retain_controls
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index

create = "DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);"
priority = "libNtve_gf_SetDialogItemRenderPriority(DialogControlLastCreated(),513,PlayerGroupAll());"


def row(field, first):
    return f"""
    {create}
    lv_base=DialogControlLastCreated();
    {create}
    {priority if first else ""}
    lv_copy /* preserve */ = DialogControlLastCreated();
    {"" if first else priority}
    gv_info.{field}=DialogControlLastCreated();
    {create}
    DialogControlSetPositionRelative(lv_base,PlayerGroupAll(),c_anchorCenter,DialogControlLastCreated(),c_anchorCenter,0,0);
    DialogControlSetPositionRelative(lv_copy,PlayerGroupAll(),c_anchorCenter,DialogControlLastCreated(),c_anchorCenter,0,0);
"""


source = """// 🪟
struct Info {int a; int b;};
Info gv_info;
trigger gt_Page;
int gv_window;
void NewPage(){
    DialogCreate(480,240,c_anchorTop,30,40,false);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);
}
bool Build(bool testConds,bool runActions){
    int lv_base;
    int lv_copy;
    if(!runActions){return true;}
    NewPage();
    gv_window=DialogLastCreated();
""" + row("a",True) + row("b",False) + """
    return true;
}
void Register(){
    gt_Page=TriggerCreate("Build");
    TriggerAddEventMapInit(gt_Page);
}
void InitMap(){Register();}
"""

converted = retain_controls({},source)
assert converted.count("int gv_umsLayout50_")==4, converted
assert converted.count("/* preserve */")==2
assert converted.count(create)==6
assert retain_controls({},converted)==converted
assert retain_controls({"other": "void Call(){Register();}"},source)==source
assert not index(converted)["errors"]
for name in ("a","b"):
    assert f"DialogControlSetPositionRelative(gv_info.{name}," in converted
for changed in (
    source.replace("Register();", "Register();Register();"),
    source.replace("lv_copy /*", "Wait(0,c_timeGame); lv_copy /*"),
    source.replace("gv_info.", "Alien(lv_copy); gv_info."),
    source.replace("PlayerGroupAll()", "PlayerGroupSingle(1)"),
    source.replace("lv_base=", "lv_copy="),
    source.replace(create,create.replace("DialogLastCreated()", "OtherParent()")),
    source.replace(priority, "Consume(gv_info);"),
    source.replace("PlayerGroupAll()", "PickGroup()"),
    source.replace("    return true;", "    Alien(lv_copy); return true;").replace(row("a",True),"")
):
    assert "gv_umsLayout50_" not in retain_controls({},changed)
print("PASS deferred sibling placement, two rows, escaped locals, callbacks and non-BMP comments")
code, report = generate(converted, [], [], expanded=True)

from ums_scenario.verification.layout_groups import verify
from ums_scenario.parser.lexer import tokens, pairs


def check(text, manifest):
    stream = list(tokens(text))
    return verify(stream,pairs(stream),manifest.splitlines())


assert check(code,report)==4
for field in ("gv_info.a","gv_info.b"):
    assert "Supported\tControl\t"+field+"\t" in report
for changed, rows in (
    (code.replace("UMSF49_CheckSibling(k,", "Lost(k,"),report),
    (code.replace("UMSF49_CheckSibling(\"", "Lost(\""),report),
    (code.replace("gv_info.a=UMSF48_PrepareRaw","gv_info.b=UMSF48_PrepareRaw"),report),
    (code,report.replace("LayoutGroup50","Lost")),
    (code,report.replace("GraphAnchor49","Lost")),
):
    try:
        check(changed,rows)
    except ValueError:
        continue
    raise AssertionError("unverified sibling layout")
print("PASS projected siblings, missing capture guards, changed order and missing manifest")

from layout_peer_vm50 import exercise
exercise(code,report)
print("PASS 100 rollbacks with fresh IDs, duplicate prepares, swapped seats and damaged links")

# Reject a whole row if the only visible owner is reassigned or borrowed.
for action in ("Alien(gv_info.a);","gv_info.a = DialogControlLastCreated();"):
    changed = converted + "void Foreign(){"+action+"}"
    _, manifest = generate(changed,[],[],expanded=True)
    assert not any("gv_info.a" in row for row in manifest.splitlines() if row.startswith("LayoutGroup50"))
    assert any("gv_info.b" in row for row in manifest.splitlines() if row.startswith("LayoutGroup50"))
print("PASS unresolved member blocks only its own sibling group")
