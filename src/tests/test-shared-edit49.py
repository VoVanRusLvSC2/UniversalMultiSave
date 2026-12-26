"""Exercise stock group-wide editable text with per-seat readback."""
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
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeEditBox);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,5,0);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),100,20);
""" + bind("gv_box","Control") + """}
void InitGlobals(){gv_box[1]=c_invalidDialogControlId;gv_host[1]=c_invalidDialogId;}
void InitMap(){InitGlobals();Build();}
"""
code,report=generate(source,(),(),expanded=True)
assert "SharedEdit49" in report and "Supported\tControl\tgv_box[i0]" in report, report[:900]
assert not index(code)["errors"]
def verify(script):
    stream=list(tokens(script))
    return verify_shared_ui(stream,pairs(stream),report.splitlines())

assert verify(source+code)==2
for changed in ("k,0,true", "k,p,false"):
    broken=code.replace("UMSF49_SharedEdit("+changed+")","UMSF49_SharedButton("+changed+")")
    try:
        verify(source+broken)
    except ValueError:
        continue
    raise AssertionError(changed)
for bad in (source.replace("PlayerGroupAll(),100", "PlayerGroupSingle(2),100"),
            source+"void Leak(){ Unknown(gv_box[1]); }"):
    assert "SharedEdit49" not in generate(bad,(),(),expanded=True)[1]
print("PASS shared edit readback, preflight and opaque effects")
