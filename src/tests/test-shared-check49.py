"""Exercise stock group-wide checkboxes with seat-specific wildcard callbacks."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_shared_ui, tokens, pairs
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index


def bind(field, prefix):
    return f"""
    group=PlayerGroupAll();
    seat=-1;
    while(true) {{
        seat=PlayerGroupNextPlayer(group,seat);
        if(seat<0) {{ break; }}
        {field}[seat]=Dialog{prefix}LastCreated();
    }}
"""


source = """int[17] gv_box;
int[17] gv_host;
void Build() {
    playergroup group;
    int seat;
    DialogCreate(500,400,c_anchorCenter,-10,0,true);
""" + bind("gv_host","") + """
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeCheckBox);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,5,0);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),100,20);
""" + bind("gv_box","Control") + """}
trigger gt_Checked;
bool gt_Checked_Func(bool testConds,bool runActions) {
    if (EventDialogControl()==gv_box[EventPlayer()]) {
        libNtve_gf_SetDialogItemChecked(gv_box[EventPlayer()],false,PlayerGroupSingle(EventPlayer()));
    }
    return true;
}
void Init() {
    gt_Checked=TriggerCreate("gt_Checked_Func");
    TriggerAddEventDialogControl(gt_Checked,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeChecked);
}"""
code,report=generate(source,(),(),expanded=True)
assert "SharedCheck49" in report and "Supported\tControl\tgv_box[i0]" in report, (index(source)["triggers"],index(source).get("sharedChecks"),report[:400])
assert not index(code)["errors"]


def verify(script):
    stream=list(tokens(script))
    return verify_shared_ui(stream,pairs(stream),report.splitlines())


assert verify(source+code)==2
for old,new in (("EventDialogControl()==gv_box[EventPlayer()]", "EventDialogControl()==gv_box[1]"),
                ("c_invalidDialogControlId","gv_box[1]"), ("c_playerAny","1")):
    changed=source.replace(old,new)
    assert "SharedCheck49" not in generate(changed,(),(),expanded=True)[1]
    try:
        verify(changed+code)
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS shared checkbox event player, wildcard registration and packed route")

extracted = source.replace("    if (EventDialogControl()", "    UMSX_Action8(); return true; }\nbool UMSX_Action8() {\n    if (EventDialogControl()")
assert verify(extracted+code)==2
try:
    verify(extracted.replace("UMSX_Action8();","UMSX_Action9();")+code)
except ValueError:
    pass
else:
    raise AssertionError("unreachable comparison")

button = source[:source.index("    DialogControlCreate")] + """
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),80,20,c_anchorTop,5,0,StringToText(""),StringToText("Buy"),"");
""" + source[source.index("    group=PlayerGroupAll();",source.index("    DialogControlCreate")):]
button = button.replace("c_triggerControlEventTypeChecked","c_triggerControlEventTypeClick").replace(
    "libNtve_gf_SetDialogItemChecked(gv_box[EventPlayer()],false,PlayerGroupSingle(EventPlayer()))",
    "DialogControlSetEnabled(gv_box[EventPlayer()],PlayerGroupSingle(EventPlayer()),false)")
code,report=generate(button,(),(),expanded=True)
assert "SharedButton49" in report and "Supported\tControl\tgv_box[i0]" in report, report[:700]
assert not index(code)["errors"]
assert verify(button+code)==2
for old,new in (("EventDialogControl()==gv_box[EventPlayer()]", "EventDialogControl()==gv_box[1]"),
                ("c_triggerControlEventTypeClick","c_triggerControlEventTypeChecked"),
                ("c_playerAny","1")):
    changed=button.replace(old,new)
    assert "SharedButton49" not in generate(changed,(),(),expanded=True)[1]
    try:
        verify(changed+code)
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS shared button owner, click subscription and player index")

passive=button.split("trigger gt_Checked;")[0]
code,report=generate(passive,(),(),expanded=True)
assert "SharedButton49" in report and verify(passive+code)==2
assert "SharedButton49" not in generate(passive+"void Escape(){ Unknown(gv_box[1]); }",(),(),expanded=True)[1]
print("PASS passive button closed uses and escaping alias")

raw=button.replace(next(line for line in button.splitlines() if "CreateDialogItemButton" in line), """
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,5,0);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),80,20);
    libNtve_gf_SetDialogItemText(DialogControlLastCreated(),StringToText("Buy"),PlayerGroupAll());
""")
code,report=generate(raw,(),(),expanded=True)
assert "SharedRawButton49" in report,report[:550]
assert verify(raw+code)==2

for old in ("UMSX_DialogControlSetSize(id,PlayerGroupAll(),", "UMSL47_ForgetControl(p);",
            "UMSX_DialogControlCreate(owner,c_triggerControlTypeButton);", "UMSF49_SharedButton(k,p,false)"):
    assert old in code
    try:
        verify(raw+code.replace(old,"Broken"))
    except ValueError:
        continue
    raise AssertionError(old)
for change in (raw.replace("PlayerGroupAll(),80,20","PlayerGroupSingle(2),80,20"),
               raw.replace("c_triggerControlTypeButton","c_triggerControlTypeImage"),
               raw.replace("libNtve_gf_SetDialogItemText","Unknown")):
    assert "SharedRawButton49" not in generate(change,(),(),expanded=True)[1]
print("PASS raw shared button, all-seat defaults, retirement and packed readback")

native=passive.replace(next(l for l in passive.splitlines() if "CreateDialogItemButton" in l),
    '    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),80,20,c_anchorTop,5,0,StringToText("Buy"),ColorWithAlpha(0,0,0,0),false,2.0);')
native+="""
void InitGlobals(){gv_box[1]=c_invalidDialogControlId;gv_host[1]=c_invalidDialogId;}
void InitMap(){InitGlobals();Build();}
"""
code,report=generate(native,(),(),expanded=True)
assert "SharedNativeLabel49" in report,report[:450]
assert verify(native+code)==2
for extra in ("Alien(gv_box[1]);","DialogControlDestroy(gv_box[1]);","InitGlobals();",
              'libNtve_gf_SetDialogItemStyle(gv_box[1],"Later",PlayerGroupAll());'):
    assert "SharedNativeLabel49" not in generate(native+"void Late(){"+extra+"}",(),(),expanded=True)[1]
print("PASS static native alias caption, no untracked style override")
