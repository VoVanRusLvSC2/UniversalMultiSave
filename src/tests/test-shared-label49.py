"""Exercise stock group-wide labels with per-seat tint and explicit constructor baselines."""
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


source = """int[17] gv_label;
int[17] gv_host;
void Build() {
    playergroup group;
    int seat;
    DialogCreate(500,400,c_anchorCenter,-10,0,true);
""" + bind("gv_host","") + """
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,5,0);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),100,20);
    libNtve_gf_SetDialogItemText(DialogControlLastCreated(),StringExternal("Greeting"),PlayerGroupAll());
    libNtve_gf_SetDialogItemColor(DialogControlLastCreated(),Color(0,0,0),PlayerGroupAll());
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Title",PlayerGroupAll());
""" + bind("gv_label","Control") + """}
void Change() {
    libNtve_gf_SetDialogItemColor(gv_label[EventPlayer()],Color(100,100,100),PlayerGroupSingle(EventPlayer()));
}"""
code,report=generate(source,(),(),expanded=True)
assert "SharedLabel49" in report and "Supported\tControl\tgv_label[i0]" in report, report
assert not index(code)["errors"]
assert code.count("void UMSX_StockPosition47(")==1
for action in ("gv_label[1]=c_invalidDialogControlId;", "Other(gv_label[1]);", "DialogControlDestroy(gv_label[1]);"):
    _,bad=generate(source+"void Later(){"+action+"}",(),(),expanded=True)
    assert "SharedLabel49" not in bad
print("PASS shared label constructor baseline, tint, escape and destruction")


def verify(script):
    stream=list(tokens(script))
    return verify_shared_ui(stream,pairs(stream),report.splitlines())


assert verify(code)==2
for step in ("UMSX_StockPosition47(p);", "UMSF49_SharedLabel(k,0,true)",
             "UMSF49_SharedLabel(k,p,false)", "UMSX_CheckStock47(k,p);"):
    try:
        verify(code.replace(step,"true"))
    except ValueError:
        continue
    raise AssertionError(step)
print("PASS shared labels reject missing live capture, preflight and deferred readback")

startup=source+"""
void InitGlobals() { gv_label[1]=c_invalidDialogControlId; }
void InitMap() { InitGlobals(); Build(); }
"""
_,initialized=generate(startup,(),(),expanded=True)
assert "SharedLabel49" in initialized
_,reinitialized=generate(startup+"void Again(){ InitGlobals(); }",(),(),expanded=True)
assert "SharedLabel49" not in reinitialized
print("PASS startup clear is distinct from later invalidation")
