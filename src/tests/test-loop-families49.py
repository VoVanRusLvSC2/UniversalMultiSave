"""Bounded widget loops must retain every original slot and the final iterator."""
import json
from ums_scenario.frontend.recovery_ast import index, _worker_parser, _parser_input
from ums_scenario.analysis.scalar_widgets import scalar_families
source="""
int gv_host;
int[5] gv_buttons;
int gv_tail;
void Build(){
    int i;
    DialogCreate(600,180,c_anchorBottom,0,0,true);
    gv_host=DialogLastCreated();
    i=1;
    for(;i<=4;i+=1){
        libNtve_gf_CreateDialogItemButton(DialogLastCreated(),60,60,c_anchorLeft,i*60,10,StringToText(""),StringToText(""),"");
        gv_buttons[i]=DialogControlLastCreated();
    }
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    gv_tail=DialogControlLastCreated();
}
"""
def plan(text):
    vm,_=_worker_parser()
    return json.loads(vm.get("umsDialogBuilders")(_parser_input(text),True,"[]",True,"[]",False,False,"[]"))
def bind(text):
    return scalar_families(text,index(text),{"gv_host":"Dialog","gv_buttons[]":"Control","gv_tail":"Control"},[])

family=bind(source)
assert family["gv_host"][2]==("gv_buttons[]","gv_tail")
assert family["gv_tail"][0]=="gv_host"
assert "for(;i<=4;i+=1)" in family["gv_host"][1]
assert "gv_buttons[i]=UMSL47_DialogControlLastCreated()" in family["gv_host"][1]
assert "gv_host" not in bind(source.replace("i<=4","i<=5"))
assert "gv_host" not in bind(source.replace("i+=1","i+=2"))
assert "gv_host" not in bind(source.replace("gv_buttons[i]","gv_buttons[1]"))
assert "gv_host" not in bind(source.replace("gv_buttons[i]","Unknown();gv_buttons[i]"))
assert "gv_host" not in bind(source.replace("gv_buttons[i]","i+=1;gv_buttons[i]"))
fixture="const int limit=4;"+source.replace("i<=4","i<=limit")
assert "gv_host" in bind(fixture)
assert "gv_host" not in bind(fixture.replace("const int","int"))
alias=source.replace("int gv_tail;", "int gv_tail; int[5] gv_copy;").replace(
    "gv_buttons[i]=", "gv_copy[i]=DialogControlLastCreated(); gv_buttons[i]=")
assert not plan(alias)["loopFamilies"]
