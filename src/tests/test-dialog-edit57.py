"""An edit input belongs to the constructor tracked on both native cursors."""
import json
from ums_scenario.frontend.recovery_ast import _parser_input, _worker_parser
from ums_scenario.fields import generate

vm, _ = _worker_parser()
source = """
struct Form { int panel; int entry; };
Form gv_form;
void InitGlobals() {
    gv_form.panel=c_invalidDialogId;
    gv_form.entry=c_invalidDialogControlId;
}
void Build() {
    DialogCreate(200,40,c_anchorCenter,0,0,false);
    DialogSetRenderPriority(DialogLastCreated(),5);
    gv_form.panel=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeEditBox);
    libNtve_gf_SetDialogItemEditorValue(DialogControlLastCreated(),"initial",PlayerGroupAll());
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),180,30);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,5);
    gv_form.entry=DialogControlLastCreated();
}
"""

def read(script):
    result = json.loads(vm.get("umsDialogBuilders")(
        _parser_input(script), True, '["gv_form.panel","gv_form.entry"]',
        False, "[]", False, False, "[]"))
    return result.get("children", {}).get("gv_form.entry")

owner, recipe = read(source)
assert owner == "gv_form.panel"
assert 'DialogControlCreate(gv_form.panel' in recipe and '"initial"' in recipe
for bad in (
    source.replace("EditBox", "Button"),
    source.replace('"initial"', "External()"),
    source.replace("PlayerGroupAll()", "PlayerGroupSingle(2)"),
    source.replace("libNtve_gf_Set", "Wait(1,c_timeGame);libNtve_gf_Set"),
    source.replace("DialogControlLastCreated(),\"initial\"", "gv_form.entry,\"initial\""),
):
    assert not read(bad)
print("PASS direct edit input requires a stable initializer on the same live cursor")
code, report = generate(source, [], [], expanded=True)
marker = "BuilderControl49\tControl\tgv_form.entry\tgv_form.panel\tc_triggerControlTypeEditBox\tChild"
assert marker in report, report
assert "Supported\tControl\tgv_form.entry\t" in report
assert "UMSF49_SharedEdit(key,id,before)" in code
assert marker not in generate(source + "void Foreign(){Escape(gv_form.entry);}", [], [], expanded=True)[1]
print("PASS direct edit input has an owned builder and a typed text check")

from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.click_routes import verify_click_routes
from ums_scenario.verification.live_owners import verify_live_owners

def check_input(script, rows):
    stream=list(tokens(script))
    verify_live_owners(stream,pairs(stream),rows.splitlines())

check_input(code, report)
for old in ("UMSF49_SharedEdit(key,id,before)",
            "DialogControlGetPropertyAsString(id,c_triggerControlPropertyEditText,q)"):
    assert old in code
    try:
        check_input(code.replace(old, "true"), report)
    except ValueError:
        continue
    raise AssertionError("Missing live edit readback accepted")
for bad in (report.replace(marker, marker.replace("Child", "Raw48")),
            report.replace("DialogControlSetSize", "UnknownSize")):
    assert report != bad
    try:
        check_input(code, bad)
    except ValueError:
        continue
    raise AssertionError("Changed edit input contract accepted")
print("PASS packed edit inputs require all property checks and the original binding")

for event, route in (("Click", "ChildReverseClick57"), ("MouseEnter", "ChildPointer50")):
    observed = source + """
trigger gt_Input;
bool gt_Input_Func(bool testConds,bool runActions){
    if (!runActions){return true;}
    if (!((gv_form.entry == EventDialogControl()))) {return false;}
    libNtve_gf_SetDialogItemEditorValue(gv_form.entry,"reset",PlayerGroupSingle(EventPlayer()));
    return true;
}
void InitMap(){
    gt_Input=TriggerCreate("gt_Input_Func");
    TriggerAddEventDialogControl(gt_Input,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeEVENT);
}
""".replace("TypeEVENT","Type"+event)
    code, report = generate(observed, [], [], expanded=True)
    assert marker in report and route+"\tControl\tgv_form.entry\t" in report, report
    check_input(code, report)
    def verify(script):
        stream = list(tokens(script))
        verify_click_routes(stream, pairs(stream), report.splitlines())
    verify(code + observed)
    for bad in (
        observed.replace("gv_form.entry == EventDialogControl()", "EventDialogControl() == gv_form.entry"),
        observed.replace("gv_form.entry == EventDialogControl()", "gv_form.panel == EventDialogControl()"),
        observed.replace("c_playerAny", "2"),
    ):
        try:
            verify(code + bad)
        except ValueError:
            continue
        raise AssertionError("Wrong listener or control accepted for " + event)
print("PASS reversed direct click and pointer routes retain the authored comparison")

# A scalar input can also be published under one literal window array slot.
host = """
int[5] gv_windows;
int gv_entry;
void InitGlobals(){
    int i;
    for(i=0;i<5;i+=1){gv_windows[i]=c_invalidDialogId;}
    gv_entry=c_invalidDialogControlId;
}
bool CreateForm(bool testConds,bool runActions){
    if (!runActions){return true;}
    DialogCreate(200,40,c_anchorCenter,0,0,false);
    gv_windows[2]=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeEditBox);
    gv_entry=DialogControlLastCreated();
    libNtve_gf_SetDialogItemEditorValue(DialogControlLastCreated(),"initial",PlayerGroupAll());
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),180,30);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,5);
    return true;
}
"""
code, report = generate(host, [], [], expanded=True)
proof = "GraphControl49\tControl\tgv_entry\tgv_windows[2]\tEditBox\tDialogControlCreate\t"
assert proof in report and "Supported\tControl\tgv_entry\t" in report, report
check_input(code, report)
for bad in [
    host.replace("gv_windows[2]", "gv_windows[index]"),
    host + "void Rebind(){DialogCreate(50,40,c_anchorTop,0,0,false);gv_windows[2]=DialogLastCreated();}",
    host + "void Leak(){Escape(gv_entry);}",
    host.replace('libNtve_gf_SetDialogItemEditorValue(DialogControlLastCreated(),"initial",PlayerGroupAll());', ''),
    host.replace('gv_entry=DialogControlLastCreated();', 'Wait(1,c_timeGame);gv_entry=DialogControlLastCreated();'),
]:
    assert "GraphControl49\tControl\tgv_entry\t" not in generate(bad, [], [], expanded=True)[1]
for bad in (report.replace(proof, proof.replace("[2]", "[3]")),
            report.replace("DialogControlSetSize", "UntrackedSize")):
    assert bad != report
    try:
        check_input(code, bad)
    except ValueError:
        continue
    raise AssertionError("Projected input accepted an inconsistent binding or operation")
print("PASS projected input follows one literal slot and requires initialized edit text")
