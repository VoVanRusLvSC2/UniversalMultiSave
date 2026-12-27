from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from audit_ui_lifetime import ui_evidence

source="""// non-BMP text before the first registration 🚀
int gv_panel;
int[4] gv_button;
void Setup() {
    DialogCreate(70,50,c_anchorTop,0,0,true);
    gv_panel=DialogLastCreated();
    DialogControlCreate(gv_panel,c_triggerControlTypeButton);
    gv_button[1]=DialogControlLastCreated();
}
void Close() {
    DialogDestroy(gv_panel);
}
"""
rows=["Partial\tDialog\tgv_panel\tExisting window", "Partial\tControl\tgv_button[i0]\tExisting control",
      "Supported\tControl\tgv_unused\tDefault", "Partial\ttrigger\tgt_X\tLive"]
owner,control=ui_evidence({"create.galaxy":source,"module.galaxy":"void Hide(){DialogControlDestroy(gv_button[1]);}"},rows)
assert owner["registrations"]==[dict(file="create.galaxy",line=6,function="Setup")]
assert control["registrations"]==[dict(file="create.galaxy",line=8,function="Setup")]
assert control["owners"]==["gv_panel"]
assert {r["function"] for r in control["retirements"]}=={"Hide","Close"}
assert {"direct-destroy","parent-destroy","indexed"}<=set(control["flags"])
assert "parent-destroy" not in owner["flags"]
print("PASS UI lifetime inventory links indexed registrations and original line numbers to parent and child retirement")

_,child=ui_evidence({"main":source.replace("Create(gv_panel,", "Create(DialogLastCreated(),")},rows)
assert child["owners"]==["gv_panel"] and "parent-destroy" in child["flags"]
_,child=ui_evidence({"main":source.replace("Create(gv_panel,", "Create(DialogLastCreated(),").replace(
    "gv_panel=DialogLastCreated();",""), "foreign":source.replace("gv_button","gv_other")},rows)
assert child["owners"]==["<anonymous>"]
print("PASS LastCreated evidence joins named owners only inside the same source")

_,control=ui_evidence({"bad.galaxy":"void Invalid( {","main.galaxy":"void Drop(){DialogDestroyAll();}"},rows)
assert control["parseErrors"]==["bad.galaxy"]
assert {"parse-error","unresolved-registration","indirect-or-global-destroy"}<=set(control["flags"])
assert not control["registrations"]
print("PASS incomplete AST and global destruction remain explicit in lifetime evidence")

late=source.replace("gv_button[1]=", "Wait(0.0, c_timeGame);\n    gv_button[1]=")
_,child=ui_evidence({"main":late},rows)
assert not child["registrations"] and "getter-after-wait" in child["flags"]
assert child["unprovenGetters"]==[dict(file="main",line=9,function="Setup",
                                       precedingCall="Wait",beforeWait="DialogControlCreate")]
late=late.replace("Wait(0.0, c_timeGame);","Wait(0.0, c_timeGame); Other();")
_,child=ui_evidence({"main":late},rows)
assert "getter-after-wait" not in child["flags"]
assert child["unprovenGetters"][0]["precedingCall"]=="Other"
print("PASS a LastCreated assignment separated by Wait is reported without authorizing a constructor")

# Two independent startup workers can reuse one variable for different windows.
second="""void More() {
    DialogCreate(90, 50, c_anchorTop, 0, 0, true);
    gv_panel=DialogLastCreated();
}
"""
for width, expected in [(90,2),(70,1)]:
    first,child=ui_evidence({"main":source,"second":second.replace("90",str(width))},rows)
    for record in (first,child):
        origins=record["dialogConstructors"]
        assert [(o["function"],o["line"],o["variant"]) for o in origins]==[("Setup",5,1),("More",2,expected)]
        assert ("distinct-dialog-constructors" in record["flags"])==(expected==2)
print("PASS UI inventory exposes different parent construction sites without treating whitespace as a change")

countdown="""// 🚀
int gv_panel;
void Countdown(){
    DialogCreate(70,50,c_anchorTop,0,0,true);
    gv_panel=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),1,1,c_anchorTop,0,0,null,null,false,1.0);
    while(true){
        libNtve_gf_SetDialogItemText(DialogControlLastCreated(),null,PlayerGroupAll());
        Wait(1.0,c_timeGame);
    }
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),1.0,100.0);
}
"""
def labels(text):
    return ui_evidence({"label.galaxy":text},["Partial\tDialog\tgv_panel\tExisting window"])[0]["delayedLabels"]

events=labels(countdown)
assert [(e["constructorLine"],e["line"],e["loop"]) for e in events]==[(6,8,True),(6,11,False)]
assert all(e["function"]=="Countdown" for e in events)
assert not labels(countdown.replace("Wait(1.0,c_timeGame);","/* Wait(1.0,c_timeGame); */"))
assert not labels(countdown.replace("while(true)","OtherFactory(); while(true)"))
assert not labels(countdown.replace("DialogControlLastCreated()","gv_button"))
print("PASS implicit label reads after a wait include loop back edges and the following fade")
