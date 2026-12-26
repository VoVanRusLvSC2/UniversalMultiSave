"""Borrow a checkbox to read its state without re-running profile writes."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.compiler.stock_forms import bind
from ums_scenario.verification.decorations import verify_forms
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key

source="""
int gv_form;
int gv_box;
trigger gt_change;
bank gv_profile;
void Make(){
    DialogCreate(200,100,c_anchorCenter,0,0,false);
    gv_form=DialogLastCreated();
    libNtve_gf_CreateDialogItemCheckBox(DialogLastCreated(),30,30,c_anchorLeft,1,1,StringToText(""),true);
    gv_box=DialogControlLastCreated();
}
void Read(int item){
    if(libNtve_gf_DialogItemIsChecked(item,1)){BankSave(gv_profile);}
}
void Forward(int value){Read(value);}
bool Change(bool c,bool a){
    if(EventDialogControl()==gv_box){Forward(gv_box);}
    return true;
}
void Init(){
    gt_change=TriggerCreate("Change");
    TriggerAddEventDialogControl(gt_change,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeChecked);
}
"""
def plan(code,includes=frozenset()):
    assert not index(code)["errors"]
    builders,rows={},[]
    _,checks=bind(code,rows,{"gv_form"},set(),{"gv_box":"gv_form"},
                  {"gv_box":"c_triggerControlTypeCheckBox"},builders,{"gt_change":"Change"},includes)
    return builders,rows,checks

builders,rows,checks=plan(source)
assert checks=={"gv_box":"CheckBox"},(checks,index(source)["widgets"]["stockForms"])
assert not plan(source,{"Read"})[2]
for bad in ("Escape(item);","item=2;","Read(item);","Forward(item);","gv_box=item;"):
    assert not plan(source.replace("BankSave(gv_profile);",bad))[2],bad
body=builders["gv_form"]
assert "BankSave" not in body and "Forward" not in body
def verify(script):
    stream=list(tokens("void UMSX_UI"+binding_key("gv_form","Dialog")+"(){"+script+"}"))
    verify_forms([t.text for t in stream],pairs(stream),rows,
                 {'"'+binding_key("gv_box","Control")+'"':("gv_box","gv_form","c_triggerControlTypeCheckBox")},
                 {"gv_box":"gv_form"})
verify(body)
for extra in ("BankSave(gv_profile);","Forward(gv_box);"):
    try:
        verify(body+extra)
    except ValueError:
        continue
    raise AssertionError(extra)
print("PASS checked getter chains, profile isolation, recursion and escaped handles")
