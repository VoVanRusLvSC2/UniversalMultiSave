"""A gameplay draw may separate static children without entering replay."""
import json
from ums_scenario.frontend.recovery_ast import _worker_parser, _parser_input

label='libNtve_gf_CreateDialogItemLabel(menu,30,10,c_anchorTop,0,0,StringToText(""),Color(100,100,100),false,2.0);'
draw="roll=RandomInt(1,6);"
src=f"""
int menu;
int roll;
int caption;
void Build(){{
    DialogCreate(45,18,c_anchorTop,0,0,true);
    menu=DialogLastCreated();
    {label}
    {draw}
    {label}
    caption=DialogControlLastCreated();
}}
"""
def project(code,imports=()):
    vm,_=_worker_parser()
    plan=json.loads(vm.get("umsDialogBuilders")(_parser_input(code),True,"[]",False,
        "[]",False,False,"[]",json.dumps(imports)))
    body=plan["dialogs"].get("menu","")
    assert "RandomInt" not in body
    return "caption" in plan["children"] and "caption" in body

assert project(src)
for bad in ("roll=Foreign(1,6);","roll=RandomInt(6,1);","menu=RandomInt(1,6);",
            "roll=RandomInt(1,Value());",draw+draw):
    assert not project(src.replace(draw,bad)),bad
assert not project(src,["RandomInt"])
assert not project(src.replace(draw+"\n    "+label, draw+"\n    "+label.replace("30,10","roll,10")))
print("PASS static labels span a gameplay draw without calling it during replay")
