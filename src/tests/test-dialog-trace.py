from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from audit_ui_lifetime import dialog_families, dialog_trace, index

source="""// Unicode 🚀
int gv_dialog;
int gv_second;
int gv_control;
void Init() {
    DialogCreate(1,2,c_anchorTop,0,0,true);
    gv_dialog = DialogLastCreated();
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    gv_control = DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
}"""

def trace(s):
    return dialog_trace({"a":s})

def direct(s):
    facts=index(s)["widgets"]
    owners={p:h for p,k,h in facts["widgetOwners"]}
    assert owners["gv_dialog"].startswith("#")
    return owners["gv_control"]==owners["gv_dialog"]

assert direct(source)
assert trace(source)[-1]["assignments"]==["gv_dialog"]
assert [(r["line"],r["constructorLine"],r["operation"],r["fields"]) for r in trace(source)]==[
    (7,6,"=",["gv_dialog"]),(8,6,"DialogSetVisible",["gv_dialog"]),
    (9,6,"DialogControlCreate",["gv_dialog"])]
double=source.replace("gv_control =","DialogCreate(1,2,c_anchorTop,0,0,true); gv_second=DialogLastCreated(); gv_control =")
assert not direct(double)
assert trace(double)[-1]["fields"]==["gv_second"]
alias=source.replace("gv_control =","gv_second=DialogLastCreated(); gv_control =")
assert trace(alias)[-1]["fields"]==["gv_dialog","gv_second"]
assert trace(alias)[-1]["assignments"]==["gv_dialog","gv_second"]
for barrier in ["Wait(0.0,c_timeGame);","Other();","DialogDestroy(gv_dialog);",
                "if (true) { DialogCreate(1,2,c_anchorTop,0,0,true); }"]:
    altered=source.replace("gv_control =",barrier+"gv_control =")
    assert not direct(altered),barrier
    assert trace(altered)[-1]["constructorLine"] is None,barrier
nested=source.replace("c_triggerControlTypeButton","AnotherFactory()")
assert not direct(nested) and trace(nested)[-1]["fields"]==[]
loop=source.replace("gv_control =","while (true) { gv_control =").replace("Button);","Button); }")
assert direct(loop)
bad=loop.replace("Button);","Button); Other();")
assert not direct(bad)
branch=source.replace("gv_control =","""if (false) { DialogCreate(1,2,c_anchorTop,0,0,true); }
    else if (true) { gv_control =""").replace("Button);","Button); Other(); }")
assert direct(branch) and trace(branch)[-1]["fields"]==["gv_dialog"]
for cond in ["if (false)", "if (true)"]:
    assert not direct(branch.replace(cond,"if (Unknown())"))
after=branch.replace("Other(); }","Other(); } DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);")
assert trace(after)[-1]["constructorLine"] is None
back=branch.replace("if (false)","while (true) { if (false)").replace("Other(); }","Other(); } }")
assert not direct(back)
handoff=branch.replace("gv_control = DialogControlCreate","DialogControlCreate").replace(
    "Button); Other();","Button); gv_control=DialogControlLastCreated(); Other();")
assert direct(handoff)
assert not direct(handoff.replace("if (true)","if (Unknown())"))
assert not direct(source.replace("DialogLastCreated(),c_trigger","DialogLastCreated(1),c_trigger"))
report=["Partial\tDialog\tgv_dialog\tExisting window",
        "LiveOwnerCheck\tControl\tgv_control\tgv_dialog",
        "BuilderControl49\tControl\tgv_control\tgv_dialog\tLabel",
        "Supported\tControl\tgv_control\tTest",
        "Unrelated\tControl\tignored\tgv_dialog",
        "ProjectedChild48\tControl\tmissing\tgv_dialog",
        "ChildPresence48\tControl\tother\tgv_dialog",
        "Partial\tControl\tother\tUnknown layout"]
family,=dialog_families(report,trace(source))
assert family["supportedChildren"]==["gv_control"] and family["unverifiedChildren"]==["missing","other"]
assert family["sites"]==1 and family["reads"]==3 and family["operations"]==["DialogControlCreate","DialogSetVisible"]
assert dialog_families(report,trace(alias))[0]["sites"]==0
assert dialog_families(report,dialog_trace({"a":source,"b":source}))[0]["sites"]==2
assert trace(source.replace("gv_dialog = DialogLastCreated();",""))[-1]["fields"]==[]
both=dialog_trace({"a":source,"b":source.replace("gv_dialog","gv_second")})
assert all(r["fields"]==["gv_dialog" if r["file"]=="a" else "gv_second"] for r in both)
try:
    trace("void broken( {DialogLastCreated();")
    raise AssertionError("invalid input accepted")
except ValueError:
    pass
print("PASS implicit owners, duplicate shapes, aliases, anonymous dialogs, branches, loops, waits and foreign calls")
