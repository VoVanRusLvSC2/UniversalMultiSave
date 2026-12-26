from ums_scenario.frontend.recovery_ast import index
source="""int gv_ui;
int gv_meter;
void Init(){
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    gv_ui=DialogLastCreated();
    DialogControlCreate(gv_ui,c_triggerControlTypeProgressBar);
    gv_meter=DialogControlLastCreated();
    libNtve_gf_SetDialogItemMinimumValue(gv_meter,0.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemMaximumValue(gv_meter,100.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemCurrentValue(gv_meter,42.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemFillColor(gv_meter,Color(10,20,30),PlayerGroupAll());
}
"""
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import verify_worker

def claims(text):
    return index(text)["widgets"]["rawControls"]

assert claims(source)[0][1]=="c_triggerControlTypeProgressBar"
assert claims(source.replace("42.0","gv_data[0].lv_value"))
for invalid in ("Choose()", "gv_data[Next()]", "gv_data[i+Next()]"):
    assert not claims(source.replace("42.0",invalid))
assert not claims(source.replace("Color(10","Color(Next()"))
assert not claims(source.replace("Color(10","CustomColor(10"))
code,report=generate(source,[],[],expanded=True)
verify_worker(code)
assert "ChildRebind\tControl\tgv_meter" in report
assert "UMSF48_CheckChildBinding(k,gv_meter,gv_ui)" in code
print("PASS progress owner, typed rebind and rejection of dynamic cursor side effects")
