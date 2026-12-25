"""Only an unambiguous immutable panel path can anchor a projected control."""
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners

source = """
int gv_frame;
int[4] gv_window;
int gv_item;
void Create(int w){DialogCreate(w,100,c_anchorTop,0,0,false);}
void Build(){
    DialogControlHookupStandard(c_triggerControlTypePanel,"Container/Test");
    gv_frame=DialogControlLastCreated();
    DialogControlSetPosition(gv_frame,PlayerGroupAll(),c_anchorTop,4,0);
    DialogCreate(77,100,c_anchorTop,0,0,false);
    gv_window[2]=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorLeft,gv_frame,c_anchorLeft,8,0);
    gv_item=DialogControlLastCreated();
}
"""
code,report=generate(source,[],[],expanded=True)
assert "PanelAnchor49" in report,report
def check(body):
    stream=list(tokens(body))
    verify_live_owners(stream,pairs(stream),report.splitlines())

check(code)
for old in ('0,"Container/Test",true','gv_frame,"Container/Test",false'):
    assert old in code
    try:
        check(code.replace(old,old.replace("Test","Different")))
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS immutable panel anchors reject changed bindings in preflight and replay")
